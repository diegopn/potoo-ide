use super::*;

impl MainWindow {
    pub(super) fn handle_debugger_snapshot(
        &mut self,
        snapshot: DebuggerSnapshot,
        sender: ComponentSender<Self>,
    ) {
        self.debugging_active = true;
        self.debugger_document_id = self.execution_document_id;
        self.right_panel_section = RightPanelSection::Debugger;
        self.right_panel_collapsed = false;
        self.output_status = format!("{} {}", self.text("Pausado na linha"), snapshot.line);
        if snapshot.source.is_none() && self.execution_document_id == self.active_document_id {
            self.debugger_learning_hint = self
                .learning_hint
                .as_ref()
                .filter(|hint| hint.line == snapshot.line)
                .cloned();
            if self.learning_cursor_line != snapshot.line
                || (self.debugger_learning_hint.is_none() && !self.learning_loading)
            {
                self.learning_cursor_line = snapshot.line;
                self.schedule_learning_refresh(sender.clone(), Duration::from_millis(40));
            }
        } else {
            self.debugger_learning_hint = None;
        }
        self.debugger_snapshot = Some(Arc::new(snapshot));
    }
}
