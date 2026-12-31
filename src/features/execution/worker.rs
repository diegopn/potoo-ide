use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use crate::languages::model::Language;

use super::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, ExecutionEvent,
    RunningProgram, STOP_SENTINEL, WorkerIo,
};

const MAX_EVENTS_PER_UI_TICK: usize = 128;

#[cfg(test)]
pub(crate) fn start(
    source: String,
    language: Language,
    document_path: Option<PathBuf>,
    project_root: Option<PathBuf>,
    debugging: bool,
) -> RunningProgram {
    start_shared(
        Arc::new(source),
        language,
        document_path,
        project_root,
        debugging,
        crate::features::robot::RobotWorld::default(),
    )
}

pub(crate) fn start_shared(
    source: Arc<String>,
    language: Language,
    document_path: Option<PathBuf>,
    project_root: Option<PathBuf>,
    debugging: bool,
    robot_world: crate::features::robot::RobotWorld,
) -> RunningProgram {
    // Execution parses its own program. Release the editor's cached parse first.
    crate::languages::integration::release_cached_analysis(language);
    let (event_sender, events) = mpsc::sync_channel(MAX_EVENTS_PER_UI_TICK * 2);
    let (input, input_receiver) = mpsc::channel();
    let (control, control_receiver) = mpsc::channel();
    let cancellable = gtk::gio::Cancellable::new();
    let worker_cancellable = cancellable.clone();
    let root = project_root.or_else(|| {
        document_path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    });

    std::thread::spawn(move || {
        let mut io = WorkerIo {
            events: event_sender.clone(),
            input: input_receiver,
            control: control_receiver,
            pending_action: None,
            debugging,
            project_root: root,
            document_path,
            robot_world,
            cancellable: worker_cancellable,
            output_bytes: 0,
            output_pending: String::new(),
            output_truncated: false,
            stopped: false,
        };
        let result = if debugging {
            match language.profile().step_debugging {
                Some(debugger) => debugger(&source, &mut io),
                None => Err(vec![ExecutionDiagnostic {
                    kind: DiagnosticKind::Runtime,
                    message: "Step debugging is unavailable for this language.".to_owned(),
                    location: None,
                }]),
            }
        } else {
            execute_source(language, &source, &mut io)
        };
        let result = match result {
            Err(diagnostics)
                if debugging
                    && diagnostics
                        .iter()
                        .any(|diagnostic| diagnostic.kind != DiagnosticKind::Runtime) =>
            {
                match crate::features::debugging::diagnostic_location(&diagnostics) {
                    Some(location) => pause_at_location(
                        location,
                        DebugPauseReason::StaticErrorNotReached,
                        diagnostics,
                        &mut io,
                    ),
                    None => Err(diagnostics),
                }
            }
            result => result,
        };
        io.flush_output();
        let stopped = io.stopped
            || result.as_ref().is_err_and(|diagnostics| {
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.message == STOP_SENTINEL)
            });
        let result = if stopped { Ok(()) } else { result };
        let _ = event_sender.send(ExecutionEvent::Finished { result, stopped });
    });

    RunningProgram {
        events,
        input,
        control,
        cancellable,
    }
}

fn pause_at_location(
    location: (usize, usize),
    reason: DebugPauseReason,
    diagnostics: Vec<ExecutionDiagnostic>,
    io: &mut WorkerIo,
) -> Result<(), Vec<ExecutionDiagnostic>> {
    let pause = WorkerIo::execution_snapshot(location.0, location.1, [], Some(reason));
    match io.await_action(pause) {
        Ok(ControlAction::Stop) => Ok(()),
        Ok(_) => Err(diagnostics),
        Err(message) => Err(vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message,
            location: Some((location.0, location.1)),
        }]),
    }
}

fn execute_source(
    language: Language,
    source: &str,
    io: &mut WorkerIo,
) -> Result<(), Vec<ExecutionDiagnostic>> {
    (language.profile().execution)(source, io)
}
