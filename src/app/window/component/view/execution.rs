use super::super::super::output_buffer::appended_output_suffix;
use super::panels::learning_concept_is_visible;
use super::*;

impl MainWindow {
    pub(super) fn sync_output_status_view(&self, widgets: &mut MainUi) {
        let ui = widgets;
        let output_buffer = &ui.workspace_ui().output_buffer;
        let output_changed = if ui.displayed_output_revision != self.output_revision {
            output_buffer.set_text(&self.output_text);
            ui.displayed_output_revision = self.output_revision;
            true
        } else if let Some(suffix) =
            appended_output_suffix(&self.output_text, ui.displayed_output_text_len)
        {
            if suffix.is_empty() {
                false
            } else {
                let mut end = output_buffer.end_iter();
                output_buffer.insert(&mut end, suffix);
                true
            }
        } else {
            output_buffer.set_text(&self.output_text);
            true
        };
        if output_changed {
            ui.displayed_output_text_len = self.output_text.len();
            if self.output_text == self.text("A saída aparecerá aqui após a execução.") {
                ui.workspace_ui()
                    .output_view
                    .add_css_class("potoo-output-placeholder-text");
            } else {
                ui.workspace_ui()
                    .output_view
                    .remove_css_class("potoo-output-placeholder-text");
            }
        }
        if ui.displayed_output_status != self.output_status {
            ui.workspace_ui()
                .output_status
                .set_text(&self.output_status);
            ui.displayed_output_status.clone_from(&self.output_status);
        }
    }
    pub(super) fn sync_execution_controls_view(
        &self,
        widgets: &mut MainUi,
        view: &ViewContext<'_>,
    ) {
        self.sync_input_controls(widgets);
        self.sync_debugger_controls(widgets, view.debugger_available);
        self.sync_learning_controls(widgets);
        self.sync_run_controls(widgets);
    }
}

mod debugger;
mod input;
mod learning;
mod run;
