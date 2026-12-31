use super::*;
use std::fmt::Write;

fn update_snapshot(
    displayed: &mut Option<Arc<DebuggerSnapshot>>,
    current: &Option<Arc<DebuggerSnapshot>>,
) -> bool {
    if let (Some(displayed), Some(current)) = (displayed.as_ref(), current.as_ref())
        && Arc::ptr_eq(displayed, current)
    {
        return false;
    }
    let changed = displayed.as_deref() != current.as_deref();
    displayed.clone_from(current);
    changed
}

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
        if update_snapshot(&mut ui.displayed_debugger_snapshot, &self.debugger_snapshot)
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
                let mut variables = if let Some(source) = &snapshot.source {
                    let mut excerpt = ui.debugger_source_excerpt.excerpt(source, snapshot.line);
                    excerpt.push_str("\n\n");
                    excerpt
                } else {
                    ui.debugger_source_excerpt.clear();
                    String::new()
                };
                if snapshot.variables.is_empty() {
                    variables.push_str(self.text("Nenhuma variável visível."));
                } else {
                    for (index, (name, value)) in snapshot.variables.iter().enumerate() {
                        if index != 0 {
                            variables.push('\n');
                        }
                        write!(variables, "{name} = {value}")
                            .expect("writing to a string cannot fail");
                    }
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
            ui.displayed_debugger_error = debugger_error;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_snapshots_share_storage_without_redrawing() {
        let snapshot = DebuggerSnapshot {
            line: 1,
            column: 1,
            variables: vec![("x".to_owned(), "1".to_owned())],
            pause_reason: None,
            source: None,
        };
        let current = Some(Arc::new(snapshot.clone()));
        let mut displayed = Some(Arc::new(snapshot));
        assert!(!update_snapshot(&mut displayed, &current));
        assert!(Arc::ptr_eq(
            displayed.as_ref().unwrap(),
            current.as_ref().unwrap()
        ));
        assert!(!update_snapshot(&mut displayed, &current));
        assert!(update_snapshot(&mut displayed, &None));
        assert!(displayed.is_none());
    }
}
