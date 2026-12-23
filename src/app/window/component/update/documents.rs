use super::*;

impl MainWindow {
    pub(super) fn handle_documents(
        &mut self,
        message: MainWindowMsg,
        sender: ComponentSender<Self>,
    ) {
        match message {
            MainWindowMsg::DocumentReadCompleted {
                project_generation,
                path,
                language_override,
                standalone,
                result,
            } => self.finish_document_read(
                project_generation,
                path,
                language_override,
                standalone,
                result,
                sender.clone(),
            ),
            MainWindowMsg::OpenFile(path) => self.open_document(path, None, sender.clone()),
            MainWindowMsg::OpenFileWithLanguage(path, language) => {
                self.open_document(path, Some(language), sender.clone())
            }
            MainWindowMsg::ActivateDocument(id) => {
                if self.documents.iter().any(|doc| doc.id == id) {
                    self.active_document_id = Some(id);
                    if self.debugger_document_id == Some(id)
                        && let Some(snapshot) = &self.debugger_snapshot
                    {
                        self.learning_cursor_line = snapshot.line;
                    }
                }
            }
            message @ (MainWindowMsg::CloseDocument(_)
            | MainWindowMsg::CloseDocumentDecision(..)
            | MainWindowMsg::SaveAndCloseDocument(_)
            | MainWindowMsg::SaveCurrent
            | MainWindowMsg::SaveAsSelected(..)
            | MainWindowMsg::SaveAsCanceled(_)
            | MainWindowMsg::RequestClose
            | MainWindowMsg::CloseAppDecision(_)) => {
                self.handle_document_save_or_close(message, sender)
            }
            MainWindowMsg::SourceChanged(source_edit, syntax_edit, buffer_revision) => {
                self.source_changed(source_edit, syntax_edit, buffer_revision, sender);
            }
            MainWindowMsg::PersistRecovery(generation) => {
                if generation == self.recovery_generation {
                    self.queue_session_recovery(sender);
                }
            }
            MainWindowMsg::SessionRecoveryFailed(generation, error) => {
                if self.session_writer.is_current(generation) {
                    self.output_status =
                        format!("{}: {error}", self.text("Não foi possível salvar a sessão"));
                }
            }
            _ => unreachable!("update message routed to the wrong domain"),
        }
    }
}

mod editing;

mod closing;
