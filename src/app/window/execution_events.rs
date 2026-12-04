use super::*;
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
                    show_portugol_file_selection_dialog(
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
                    let result = match request {
                        execution::HostRequest::GraphicsWindowIsOpen => {
                            Ok(Some(potoo_portugol_interpreter::HostValue::Logical(
                                self.graphics_host.is_open(),
                            )))
                        }
                        execution::HostRequest::JerimumPreviewStart => {
                            self.graphics_host.start_jerimum_preview().map(|value| {
                                self.right_panel_section = RightPanelSection::GamePreview;
                                self.right_panel_collapsed = false;
                                self.game_preview_active = true;
                                Some(value)
                            })
                        }
                        execution::HostRequest::Graphics {
                            function,
                            arguments,
                        } => {
                            let root = self.execution_project_root.clone();
                            self.graphics_host
                                .graphics(root.as_deref(), &function, &arguments)
                                .map(Some)
                        }
                        request => self
                            .graphics_host
                            .handle_input_request(request, response.clone()),
                    };
                    match result {
                        Ok(Some(value)) => {
                            let _ = response.send(Ok(value));
                        }
                        Ok(None) => {}
                        Err(error) => {
                            let _ = response.send(Err(error));
                        }
                    }
                }
                ExecutionEvent::LineChanged(line) => self.execution_line = Some(line),
                ExecutionEvent::Debugger(snapshot) => {
                    self.debugging_active = true;
                    self.debugger_document_id = self.execution_document_id;
                    self.right_panel_section = RightPanelSection::Debugger;
                    self.right_panel_collapsed = false;
                    self.output_status =
                        format!("{} {}", self.text("Pausado na linha"), snapshot.line);
                    if self.execution_document_id == self.active_document_id {
                        self.debugger_learning_hint = self
                            .learning_hint
                            .as_ref()
                            .filter(|hint| hint.line == snapshot.line)
                            .cloned();
                        if self.learning_cursor_line != snapshot.line
                            || (self.debugger_learning_hint.is_none() && !self.learning_loading)
                        {
                            self.learning_cursor_line = snapshot.line;
                            self.schedule_learning_refresh(
                                sender.clone(),
                                Duration::from_millis(40),
                            );
                        }
                    } else {
                        self.debugger_learning_hint = None;
                    }
                    self.debugger_snapshot = Some(snapshot);
                }
                ExecutionEvent::Finished { result, stopped } => {
                    self.cancel_file_selection(execution_id);
                    self.audio_host.stop_all();
                    self.graphics_host.finish();
                    self.game_preview_active = false;
                    let finished_document_id = self.execution_document_id;
                    let debugger_run = self.debugger_document_id == finished_document_id;
                    if debugger_run {
                        self.debugger_snapshot = None;
                        self.debugger_learning_hint = None;
                    }
                    let source_matches_execution = finished_document_id
                        .and_then(|id| self.documents.iter().find(|document| document.id == id))
                        .is_some_and(|document| {
                            self.execution_source_fingerprint
                                == Some(Self::source_fingerprint(&document.contents))
                        });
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
                    match result {
                        Ok(()) => {
                            if source_matches_execution
                                && let Some(document) = finished_document_id.and_then(|id| {
                                    self.documents.iter_mut().find(|document| document.id == id)
                                })
                            {
                                document.runtime_diagnostics = Arc::from([]);
                            }
                            self.clear_execution_diagnostics();
                            self.output_status = if stopped {
                                self.text("Execução interrompida.").to_string()
                            } else {
                                self.text("Execução concluída.").to_string()
                            };
                        }
                        Err(diagnostics) => {
                            let diagnostic_source = if source_matches_execution {
                                finished_document_id.and_then(|id| {
                                    self.documents
                                        .iter()
                                        .find(|document| document.id == id)
                                        .map(|document| {
                                            (document.language, document.contents.clone())
                                        })
                                })
                            } else {
                                None
                            };
                            let diagnostic_text = format_diagnostics(
                                &diagnostics,
                                diagnostic_source
                                    .as_ref()
                                    .map(|(language, source)| (*language, source.as_str())),
                            );
                            self.problem_text.clone_from(&diagnostic_text);
                            self.debugger_error = debugger_run;
                            self.output_status =
                                self.text("O programa terminou com um erro.").to_string();
                            if source_matches_execution {
                                if let Some(document) = finished_document_id.and_then(|id| {
                                    self.documents.iter_mut().find(|document| document.id == id)
                                }) {
                                    document.runtime_diagnostics =
                                        Arc::from(crate::features::diagnostics::from_execution(
                                            document.id,
                                            &document.name,
                                            document.path.as_deref(),
                                            document.language,
                                            &document.contents,
                                            &diagnostics,
                                        ));
                                }
                                self.execution_diagnostics = Arc::from(diagnostics);
                                self.execution_diagnostics_document_id = finished_document_id;
                                self.schedule_learning_refresh(
                                    sender.clone(),
                                    Duration::from_millis(20),
                                );
                            } else {
                                self.clear_execution_diagnostics();
                            }
                        }
                    }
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
        if document.language == Language::ApCsp {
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
        self.schedule_learning_refresh(sender.clone(), Duration::from_millis(20));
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
        );
        self.execution_input = Some(running.input);
        self.execution_control = Some(running.control);
        self.execution_cancellable = Some(running.cancellable);
        let events = running.events;
        gtk::glib::timeout_add_local(Duration::from_millis(16), move || {
            for _ in 0..MAX_EXECUTION_EVENTS_PER_TICK {
                match events.try_recv() {
                    Ok(event) => {
                        let finished = matches!(&event, ExecutionEvent::Finished { .. });
                        sender.input(MainWindowMsg::ExecutionEvent(execution_id, event));
                        if finished {
                            return gtk::glib::ControlFlow::Break;
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        return gtk::glib::ControlFlow::Continue;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        sender.input(MainWindowMsg::ExecutionLost(execution_id));
                        return gtk::glib::ControlFlow::Break;
                    }
                }
            }
            gtk::glib::ControlFlow::Continue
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

    use super::execution_snapshot;
    use crate::app::window::SourceDocument;
    use crate::languages::model::Language;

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
