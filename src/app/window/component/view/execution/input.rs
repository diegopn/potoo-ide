use super::*;

impl MainWindow {
    pub(super) fn sync_input_controls(&self, ui: &mut MainUi) {
        if ui.displayed_input_requested != self.input_requested {
            ui.workspace_ui()
                .input_row
                .set_visible(self.input_requested);
            if self.input_requested {
                if let Some(prompt) = &self.input_prompt {
                    let placeholder = match (&prompt.variable_name, &prompt.data_type) {
                        (Some(name), Some(data_type)) => format!("{} ({data_type})", name),
                        _ => self.text("Digite a entrada do programa").to_owned(),
                    };
                    ui.workspace_ui()
                        .input_entry
                        .set_placeholder_text(Some(&placeholder));
                }
                ui.workspace_ui().input_entry.grab_focus();
            } else {
                ui.workspace_ui().input_entry.set_text("");
            }
            ui.displayed_input_requested = self.input_requested;
        }
    }
}
