use super::*;

impl MainWindow {
    pub(super) fn handle_execution_finished(
        &mut self,
        execution_id: u64,
        result: Result<(), Vec<execution::ExecutionDiagnostic>>,
        stopped: bool,
        sender: ComponentSender<Self>,
    ) {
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
                    && let Some(document) = finished_document_id
                        .and_then(|id| self.documents.iter_mut().find(|document| document.id == id))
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
            Err(diagnostics) => self.apply_execution_failure(
                diagnostics,
                finished_document_id,
                source_matches_execution,
                debugger_run,
                sender,
            ),
        }
    }
    fn apply_execution_failure(
        &mut self,
        diagnostics: Vec<execution::ExecutionDiagnostic>,
        finished_document_id: Option<u64>,
        source_matches_execution: bool,
        debugger_run: bool,
        sender: ComponentSender<Self>,
    ) {
        let diagnostic_source = if source_matches_execution {
            finished_document_id.and_then(|id| {
                self.documents
                    .iter()
                    .find(|document| document.id == id)
                    .map(|document| (document.language, document.contents.clone()))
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
        self.output_status = self.text("O programa terminou com um erro.").to_string();
        if source_matches_execution {
            if let Some(document) = finished_document_id
                .and_then(|id| self.documents.iter_mut().find(|document| document.id == id))
            {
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
            self.schedule_learning_refresh(sender.clone(), Duration::from_millis(20));
        } else {
            self.clear_execution_diagnostics();
        }
    }
}
