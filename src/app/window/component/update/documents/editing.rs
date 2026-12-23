use super::*;

impl MainWindow {
    pub(super) fn source_changed(
        &mut self,
        source_edit: crate::ui::components::content_panel::SourceEdit,
        syntax_edit: Option<crate::ui::components::content_panel::SyntaxEdit>,
        buffer_revision: u64,
        sender: ComponentSender<Self>,
    ) {
        self.last_syntax_edit.set(syntax_edit);
        self.source_buffer_revision = buffer_revision;
        self.analysis_source_snapshot = None;
        let edited_document_id = self.active_document_id;
        if let Some(document) = self
            .documents
            .iter_mut()
            .find(|document| Some(document.id) == edited_document_id)
        {
            let edit_applied = document.apply_edit(source_edit);
            debug_assert!(edit_applied, "editor changes must apply in order");
            document.revision = document.revision.wrapping_add(1);
            document.diagnostics = None;
            document.runtime_diagnostics = Arc::from([]);
        }
        self.end_debug_on_edit(edited_document_id);
        self.learning_revision = self.learning_revision.wrapping_add(1);
        if self.execution_diagnostics_document_id == edited_document_id {
            self.clear_execution_diagnostics();
        }
        self.schedule_learning_refresh(sender.clone(), Duration::from_millis(280));
        self.schedule_diagnostics_refresh(sender.clone(), Duration::from_millis(280));
        self.recovery_generation += 1;
        let generation = self.recovery_generation;
        let sender_for_recovery = sender.clone();
        self.recovery_debounce
            .schedule(Duration::from_millis(800), move || {
                sender_for_recovery.input(MainWindowMsg::PersistRecovery(generation));
            });
    }
}
