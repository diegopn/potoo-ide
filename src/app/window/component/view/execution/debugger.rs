use super::*;

impl MainWindow {
    pub(super) fn sync_debugger_controls(&self, ui: &mut MainUi, debugger_available: bool) {
        ui.workspace_ui()
            .debugger_controls
            .set_visible(debugger_available);
        ui.workspace_ui()
            .debugger_controls
            .set_visible_child_name(if self.debugging_active {
                "controls"
            } else {
                "start"
            });
        ui.workspace_ui()
            .debugger_start
            .set_tooltip_text(Some(self.text(if self.active_execution_id.is_some() {
                "Interrompa a execução atual antes de iniciar a depuração."
            } else {
                "Iniciar depuração"
            })));
        ui.workspace_ui()
            .debugger_start
            .set_sensitive(self.active_execution_id.is_none());
        ui.workspace_ui().debugger_step.set_sensitive(
            self.debugging_active
                && self.active_execution_id.is_some()
                && self.debugger_snapshot.is_some(),
        );
        ui.workspace_ui().debugger_continue.set_sensitive(
            self.debugging_active
                && self.active_execution_id.is_some()
                && self.debugger_snapshot.is_some(),
        );
        ui.workspace_ui()
            .debugger_stop
            .set_visible(self.debugging_active);
        ui.workspace_ui()
            .debugger_stop
            .set_sensitive(self.debugging_active && self.active_execution_id.is_some());
        let debugger_error = self.debugger_error
            && self.active_document_id.is_some()
            && self.execution_diagnostics_document_id == self.active_document_id;
        if ui.displayed_debugger_snapshot != self.debugger_snapshot
            || ui.displayed_debugger_error != debugger_error
        {
            if let Some(snapshot) = &self.debugger_snapshot {
                let reason = match snapshot.pause_reason {
                    Some(crate::features::execution::DebugPauseReason::Step) => {
                        self.text("passo a passo")
                    }
                    Some(crate::features::execution::DebugPauseReason::Pause) => self.text("pausa"),
                    Some(crate::features::execution::DebugPauseReason::Debug) => {
                        self.text("ponto de depuração")
                    }
                    Some(crate::features::execution::DebugPauseReason::StaticErrorNotReached) => {
                        self.text("erro encontrado; trecho anterior não executado")
                    }
                    None => self.text("depuração"),
                };
                let source_name = snapshot
                    .source
                    .as_ref()
                    .and_then(|source| source.path.file_name().map(|name| name.to_string_lossy()));
                let position = format!("{} {} · {reason}", self.text("Linha"), snapshot.line);
                ui.workspace_ui()
                    .debugger_position
                    .set_text(&match source_name {
                        Some(name) => format!("{name} · {position}"),
                        None => position,
                    });
                let mut variables = if snapshot.variables.is_empty() {
                    self.text("Nenhuma variável visível.").to_owned()
                } else {
                    snapshot
                        .variables
                        .iter()
                        .map(|(name, value)| format!("{name} = {value}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                if let Some(source) = &snapshot.source {
                    variables = format!(
                        "{}\n\n{variables}",
                        ui.debugger_source_excerpt.excerpt(source, snapshot.line)
                    );
                } else {
                    ui.debugger_source_excerpt.clear();
                }
                ui.workspace_ui().debugger_variables.set_text(&variables);
                if snapshot.source.is_none()
                    && self.execution_document_id == self.active_document_id
                    && let Some(iter) = ui
                        .workspace_ui()
                        .code_buffer
                        .iter_at_line(snapshot.line.saturating_sub(1) as i32)
                {
                    ui.workspace_ui().code_buffer.place_cursor(&iter);
                }
            } else if debugger_error {
                ui.debugger_source_excerpt.clear();
                ui.workspace_ui()
                    .debugger_position
                    .set_text(self.text("Depuração encerrada com erro"));
                ui.workspace_ui()
                    .debugger_variables
                    .set_text(&self.problem_text);
            } else {
                ui.debugger_source_excerpt.clear();
                ui.workspace_ui()
                    .debugger_position
                    .set_text(self.text("Aguardando depuração"));
                ui.workspace_ui().debugger_variables.set_text(
                    self.text(
                        "Os valores das variáveis aparecerão durante a execução passo a passo.",
                    ),
                );
            }
            ui.displayed_debugger_snapshot
                .clone_from(&self.debugger_snapshot);
            ui.displayed_debugger_error = debugger_error;
        }
    }
}
