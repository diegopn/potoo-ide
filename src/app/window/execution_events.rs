use super::*;

fn execution_batch(
    first: ExecutionEvent,
    events: &std::sync::mpsc::Receiver<ExecutionEvent>,
) -> Vec<ExecutionEvent> {
    let mut batch = vec![first];
    while batch.len() < MAX_EXECUTION_EVENTS_PER_TICK
        && !matches!(batch.last(), Some(ExecutionEvent::Finished { .. }))
    {
        let Ok(event) = events.try_recv() else {
            break;
        };
        batch.push(event);
    }
    batch
}

fn debug_source_was_edited(
    debugging: bool,
    debug_document: Option<u64>,
    edited_document: Option<u64>,
) -> bool {
    debugging && edited_document.is_some() && debug_document == edited_document
}
use std::hash::{Hash, Hasher};
use std::sync::Arc;

impl MainWindow {
    pub(super) fn handle_execution_event(
        &mut self,
        execution_id: u64,
        event: ExecutionEvent,
        sender: ComponentSender<Self>,
    ) {
        if execution_reply_is_current(execution_id, self.active_execution_id) {
            match event {
                ExecutionEvent::Output(text) => self.output_text.push_str(&text),
                ExecutionEvent::ReplaceOutput(text) => {
                    self.output_text = text;
                    self.output_revision = self.output_revision.wrapping_add(1);
                }
                ExecutionEvent::ClearOutput => {
                    self.output_text.clear();
                    self.output_revision = self.output_revision.wrapping_add(1);
                }
                ExecutionEvent::InputPromptCancelled => {
                    self.input_requested = false;
                    self.input_prompt = None;
                }
                ExecutionEvent::InputRequested(prompt) => {
                    if let (Some(name), Some(data_type)) =
                        (&prompt.variable_name, &prompt.data_type)
                    {
                        self.output_status =
                            format!("{} {name} ({data_type})", self.text("Entrada solicitada:"));
                    }
                    self.input_prompt = Some(prompt);
                    self.input_requested = true;
                }
                ExecutionEvent::FileSelectionRequested {
                    extensions,
                    allow_all_files,
                } => {
                    self.input_prompt = None;
                    self.input_requested = true;
                    if self.execution_input.is_none() {
                        self.input_requested = false;
                        self.output_status = self
                            .text("Não foi possível enviar a entrada ao programa.")
                            .to_string();
                        return;
                    }
                    let cancellable = gtk::gio::Cancellable::new();
                    self.file_selection_cancellable = Some((execution_id, cancellable.clone()));
                    show_program_file_selection_dialog(
                        &self.window,
                        self.ui_language,
                        execution_id,
                        self.execution_project_root.clone(),
                        extensions,
                        allow_all_files,
                        cancellable,
                        sender.clone(),
                    );
                }
                ExecutionEvent::AudioRequest { command, response } => {
                    let root = self.execution_project_root.clone();
                    let _ = response.send(self.audio_host.handle(root.as_deref(), command));
                }
                ExecutionEvent::SystemBeep => {
                    if let Some(display) = gtk::gdk::Display::default() {
                        display.beep();
                    }
                }
                ExecutionEvent::RobotWorldChanged(world) => self.robot_world = world,
                ExecutionEvent::HostRequest { request, response } => {
                    self.handle_host_request(request, response)
                }
                ExecutionEvent::LineChanged(line) => self.execution_line = Some(line),
                ExecutionEvent::Debugger(snapshot) => {
                    self.handle_debugger_snapshot(snapshot, sender)
                }
                ExecutionEvent::Finished { result, stopped } => {
                    self.handle_execution_finished(execution_id, result, stopped, sender)
                }
            }
        }
    }

    pub(super) fn submit_program_input(&mut self, input: String) {
        if self.input_requested {
            if self
                .execution_input
                .as_ref()
                .is_some_and(|sender| sender.send(input).is_ok())
            {
                self.input_requested = false;
                self.input_prompt = None;
            } else {
                self.output_status = self
                    .text("Não foi possível enviar a entrada ao programa.")
                    .to_string();
            }
        }
    }

    pub(super) fn end_debug_on_edit(&mut self, document_id: Option<u64>) {
        if !debug_source_was_edited(
            self.debugging_active,
            self.debugger_document_id,
            document_id,
        ) {
            return;
        }
        self.send_execution_control(ControlAction::Stop);
        if let Some(id) = self.active_execution_id.take() {
            self.cancel_file_selection(id);
        }
        self.audio_host.stop_all();
        self.graphics_host.finish();
        self.game_preview_active = false;
        self.debugging_active = false;
        self.debugger_document_id = None;
        self.debugger_snapshot = None;
        self.debugger_learning_hint = None;
        self.debugger_error = false;
        self.execution_document_id = None;
        self.execution_line = None;
        self.execution_project_root = None;
        self.execution_source_fingerprint = None;
        self.execution_input = None;
        self.execution_control = None;
        self.execution_cancellable = None;
        self.input_requested = false;
        self.input_prompt = None;
        self.output_status = self.text("Execução interrompida.").to_string();
    }

    pub(super) fn handle_execution_lost(&mut self, execution_id: u64) {
        if execution_reply_is_current(execution_id, self.active_execution_id) {
            self.cancel_file_selection(execution_id);
            self.audio_host.stop_all();
            self.graphics_host.finish();
            self.game_preview_active = false;
            self.active_execution_id = None;
            self.debugging_active = false;
            self.execution_document_id = None;
            self.execution_line = None;
            self.execution_project_root = None;
            self.debugger_document_id = None;
            self.execution_source_fingerprint = None;
            self.execution_input = None;
            self.execution_control = None;
            self.execution_cancellable = None;
            self.input_requested = false;
            self.input_prompt = None;
            self.debugger_snapshot = None;
            self.debugger_learning_hint = None;
            self.problem_text = self
                .text("O interpretador foi encerrado antes de concluir o programa.")
                .to_string();
            self.output_status = self
                .text("Não foi possível concluir a execução.")
                .to_string();
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ExecutionSnapshot {
    document_id: u64,
    path: Option<PathBuf>,
    language: Language,
    contents: Arc<String>,
}

fn execution_snapshot(document: &SourceDocument) -> ExecutionSnapshot {
    ExecutionSnapshot {
        document_id: document.id,
        path: document.path.clone(),
        language: document.language,
        contents: Arc::clone(&document.contents),
    }
}

impl MainWindow {
    pub(super) fn clear_execution_diagnostics(&mut self) {
        self.execution_diagnostics = Arc::from([]);
        self.execution_diagnostics_document_id = None;
    }

    pub(super) fn source_fingerprint(source: &str) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        hasher.finish()
    }

    pub(super) fn cancel_file_selection(&mut self, execution_id: u64) {
        if self
            .file_selection_cancellable
            .as_ref()
            .is_some_and(|(picker_execution_id, _)| *picker_execution_id == execution_id)
            && let Some((_, cancellable)) = self.file_selection_cancellable.take()
        {
            cancellable.cancel();
        }
    }

    pub(super) fn start_execution(&mut self, sender: ComponentSender<Self>, debugging: bool) {
        if self.active_execution_id.is_some() {
            return;
        }
        let Some(document) = self.active_document().map(execution_snapshot) else {
            self.output_status = self.text("Abra um programa antes de executar.").to_string();
            return;
        };
        let keep_learning_hint = !debugging
            && !self.learning_loading
            && self.learning_hint.is_some()
            && self.execution_diagnostics_document_id != Some(document.document_id);

        self.output_text.clear();
        self.output_revision = self.output_revision.wrapping_add(1);
        self.problem_text.clear();
        self.input_requested = false;
        self.input_prompt = None;
        self.debugger_snapshot = None;
        self.debugger_error = false;
        self.debugger_learning_hint = None;
        self.debugging_active = debugging;
        self.execution_line = None;
        if crate::languages::integration::for_language(document.language).tool
            == crate::languages::integration::WorkspaceTool::RobotSimulator
        {
            self.robot_world.reset();
            self.right_panel_section = RightPanelSection::RobotSimulator;
            self.right_panel_collapsed = false;
        }
        if let Some(current) = self
            .documents
            .iter_mut()
            .find(|current| current.id == document.document_id)
        {
            current.runtime_diagnostics = Arc::from([]);
        }
        self.clear_execution_diagnostics();
        if keep_learning_hint {
            // The displayed hint is current. Drop its prepared program before execution.
            self.release_prepared_learning();
        } else {
            self.schedule_learning_refresh(sender.clone(), Duration::from_millis(20));
        }
        self.execution_source_fingerprint =
            Some(Self::source_fingerprint(document.contents.as_str()));
        self.output_status = self
            .text(if debugging {
                "Depuração iniciada…"
            } else {
                "Executando o programa…"
            })
            .to_string();
        let execution_id = self.next_execution_id;
        self.next_execution_id = self.next_execution_id.wrapping_add(1).max(1);
        self.active_execution_id = Some(execution_id);
        self.execution_document_id = Some(document.document_id);
        self.debugger_document_id = debugging.then_some(document.document_id);
        let execution_root = self.project_root.clone().or_else(|| {
            document
                .path
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        });
        self.execution_project_root = execution_root.clone();

        let running = execution::start_shared(
            document.contents,
            document.language,
            document.path,
            execution_root,
            debugging,
            self.robot_world,
        );
        self.execution_input = Some(running.input);
        self.execution_control = Some(running.control);
        self.execution_cancellable = Some(running.cancellable);
        let events = running.events;
        let sender = sender.input_sender().clone();
        std::thread::spawn(move || {
            let mut next_dispatch = std::time::Instant::now();
            loop {
                let Ok(first) = events.recv() else {
                    let _ = sender.send(MainWindowMsg::ExecutionLost(execution_id));
                    break;
                };
                if let Some(delay) = next_dispatch.checked_duration_since(std::time::Instant::now())
                {
                    std::thread::sleep(delay);
                }
                let batch = execution_batch(first, &events);
                let finished = matches!(batch.last(), Some(ExecutionEvent::Finished { .. }));
                // Keep at most one batch in the UI queue and preserve the frame-rate limit.
                let (handled, wait_for_ui) = std::sync::mpsc::channel();
                next_dispatch = std::time::Instant::now() + Duration::from_millis(16);
                if sender
                    .send(MainWindowMsg::ExecutionEvents(execution_id, batch, handled))
                    .is_err()
                    || finished
                    || wait_for_ui.recv().is_err()
                {
                    break;
                }
            }
        });
    }

    pub(super) fn send_execution_control(&self, action: ControlAction) {
        if action == ControlAction::Stop
            && let Some((execution_id, cancellable)) = &self.file_selection_cancellable
            && self.active_execution_id == Some(*execution_id)
        {
            cancellable.cancel();
        }
        if action == ControlAction::Stop
            && let Some(cancellable) = &self.execution_cancellable
        {
            cancellable.cancel();
        }
        if let Some(control) = &self.execution_control {
            let _ = control.send(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        ExecutionEvent, MAX_EXECUTION_EVENTS_PER_TICK, debug_source_was_edited, execution_batch,
        execution_snapshot,
    };
    use crate::app::window::SourceDocument;
    use crate::languages::model::Language;

    #[test]
    fn execution_batches_are_bounded_and_stop_at_finished() {
        let (send, receive) = std::sync::mpsc::channel();
        for index in 0..=MAX_EXECUTION_EVENTS_PER_TICK {
            send.send(ExecutionEvent::LineChanged(index)).unwrap();
        }
        send.send(ExecutionEvent::Finished {
            result: Ok(()),
            stopped: false,
        })
        .unwrap();
        send.send(ExecutionEvent::LineChanged(usize::MAX)).unwrap();

        let first = execution_batch(receive.recv().unwrap(), &receive);
        assert_eq!(first.len(), MAX_EXECUTION_EVENTS_PER_TICK);
        for (index, event) in first.into_iter().enumerate() {
            assert!(matches!(event, ExecutionEvent::LineChanged(line) if line == index));
        }
        let second = execution_batch(receive.recv().unwrap(), &receive);
        assert!(matches!(
            second.as_slice(),
            [
                ExecutionEvent::LineChanged(_),
                ExecutionEvent::Finished { .. }
            ]
        ));
        assert!(matches!(
            receive.recv().unwrap(),
            ExecutionEvent::LineChanged(usize::MAX)
        ));
    }

    #[test]
    fn editing_only_the_debugged_document_ends_its_session() {
        assert!(debug_source_was_edited(true, Some(7), Some(7)));
        assert!(!debug_source_was_edited(true, Some(7), Some(8)));
        assert!(!debug_source_was_edited(true, Some(7), None));
        assert!(!debug_source_was_edited(false, Some(7), Some(7)));
    }

    #[test]
    fn execution_snapshot_carries_current_source_and_required_metadata() {
        let path = std::path::PathBuf::from("programa.por");
        let mut document = SourceDocument::new(
            42,
            Some(path.clone()),
            "programa.por".to_owned(),
            Language::Portugol,
            "versão atual".to_owned(),
            Some("versão salva".to_owned()),
        );
        document.revision = 3;

        let snapshot = execution_snapshot(&document);

        assert_eq!(snapshot.document_id, 42);
        assert_eq!(snapshot.path, Some(path));
        assert_eq!(snapshot.language, Language::Portugol);
        assert_eq!(snapshot.contents.as_str(), "versão atual");
        assert!(Arc::ptr_eq(&snapshot.contents, &document.contents));
    }
}

mod debugger;
mod finished;
mod host;
