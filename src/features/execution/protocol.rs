use std::sync::mpsc::{Receiver, Sender};
use std::{path::PathBuf, sync::Arc};

use crate::features::media::audio::{AudioCommand, AudioResponse};
use crate::features::robot::RobotWorld;
use crate::language_api::HostValue;

pub(crate) const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub(crate) const STOP_SENTINEL: &str = "__potoo_execution_stopped__";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiagnosticKind {
    Lexical,
    Syntax,
    Type,
    Runtime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExecutionDiagnostic {
    pub(crate) kind: DiagnosticKind,
    pub(crate) message: String,
    pub(crate) location: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InputPrompt {
    pub(crate) variable_name: Option<String>,
    pub(crate) data_type: Option<String>,
    pub(crate) immediate_character: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DebugPauseReason {
    Step,
    Pause,
    Debug,
    StaticErrorNotReached,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DebuggerSnapshot {
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) variables: Vec<(String, String)>,
    pub(crate) pause_reason: Option<DebugPauseReason>,
    pub(crate) source: Option<DebugSource>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DebugSource {
    pub(crate) path: PathBuf,
    pub(crate) text: Arc<str>,
}

impl DebugSource {
    pub(crate) fn excerpt(&self, line: usize) -> String {
        let start = line.saturating_sub(3);
        self.text
            .lines()
            .enumerate()
            .skip(start)
            .take(5)
            .map(|(index, text)| {
                let marker = if index + 1 == line { '▶' } else { ' ' };
                let text: String = text.chars().take(240).collect();
                format!("{marker} {}  {text}", index + 1)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl DebuggerSnapshot {
    pub(crate) fn with_source(mut self, path: PathBuf, text: Arc<str>) -> Self {
        self.source = Some(DebugSource { path, text });
        self
    }
}

#[derive(Debug)]
pub(crate) enum HostRequest {
    KeyboardKeyPressed(i64),
    KeyboardAnyKeyPressed,
    KeyboardReadKey,
    MouseButtonPressed(i64),
    MouseAnyButtonPressed,
    MouseReadButton,
    MousePosition,
    MouseSetCursorVisible(bool),
    GraphicsWindowIsOpen,
    JerimumPreviewStart,
    Graphics {
        function: String,
        arguments: Vec<HostValue>,
    },
}

#[derive(Debug)]
pub(crate) enum ExecutionEvent {
    Output(String),
    ReplaceOutput(String),
    ClearOutput,
    InputRequested(InputPrompt),
    InputPromptCancelled,
    FileSelectionRequested {
        extensions: Vec<String>,
        allow_all_files: bool,
    },
    HostRequest {
        request: HostRequest,
        response: Sender<Result<HostValue, String>>,
    },
    AudioRequest {
        command: AudioCommand,
        response: Sender<Result<AudioResponse, String>>,
    },
    SystemBeep,
    Debugger(DebuggerSnapshot),
    RobotWorldChanged(RobotWorld),
    LineChanged(usize),
    Finished {
        result: Result<(), Vec<ExecutionDiagnostic>>,
        stopped: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ControlAction {
    Continue,
    Step,
    Stop,
}

pub(crate) struct RunningProgram {
    pub(crate) events: Receiver<ExecutionEvent>,
    pub(crate) input: Sender<String>,
    pub(crate) control: Sender<ControlAction>,
    pub(crate) cancellable: gtk::gio::Cancellable,
}
