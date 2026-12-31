use super::*;

impl MainWindow {
    pub(super) fn sync_learning_controls(&self, ui: &mut MainUi) {
        let current_debugger_hint = self
            .debugger_learning_hint
            .as_ref()
            .filter(|hint| {
                self.debugger_document_id == self.active_document_id
                    && self
                        .debugger_snapshot
                        .as_ref()
                        .is_some_and(|snapshot| snapshot.line == hint.line)
            })
            .cloned();
        if ui.displayed_debugger_learning_hint != current_debugger_hint {
            ui.workspace_ui()
                .debugger_learning
                .content_scroll
                .vadjustment()
                .set_value(0.0);
            if let Some(hint) = &current_debugger_hint {
                let topic_name = learning_topic_label(hint.topic, self.ui_language);
                ui.workspace_ui()
                    .debugger_learning
                    .line_title
                    .set_text(&format!(
                        "{} {} · {topic_name}",
                        self.text("Linha"),
                        hint.line
                    ));
                let (explanation, concept, experiment) = learning_copy(hint, self.ui_language);
                ui.workspace_ui()
                    .debugger_learning
                    .explanation
                    .set_text(&explanation);
                ui.workspace_ui()
                    .debugger_learning
                    .experiment
                    .set_text(&experiment);
                ui.workspace_ui()
                    .debugger_learning
                    .experiment_section
                    .set_visible(!experiment.is_empty());
                let show_learning_concept = learning_concept_is_visible(hint.topic, &concept);
                ui.workspace_ui()
                    .debugger_learning
                    .concept_section
                    .set_visible(show_learning_concept);
                ui.workspace_ui()
                    .debugger_learning
                    .concept_title
                    .set_text(&format!("{} {topic_name}", self.text("Conceito:")));
                ui.workspace_ui()
                    .debugger_learning
                    .concept_text
                    .set_text(&concept);
                content_panel::show_learning_problems(
                    &ui.workspace_ui().debugger_learning.problem_list,
                    &ui.workspace_ui().debugger_learning.problem_empty,
                    &hint.problems,
                    self.ui_language,
                    Some(hint.language),
                    &ui.workspace_ui().code_buffer,
                    ui.workspace_ui().code_view.upcast_ref(),
                );
                ui.workspace_ui()
                    .debugger_learning
                    .problem_empty
                    .set_text(self.text("Nenhum problema conhecido nesta linha."));
                ui.workspace_ui().debugger_learning.problem_empty.set_text(self.text(
                    if hint.topic == LearningTopic::Unrecognized {
                        "A análise não reconheceu esta construção; não foi possível verificar problemas."
                    } else {
                        "Nenhum problema conhecido nesta linha."
                    },
                ));
            } else {
                ui.workspace_ui()
                    .debugger_learning
                    .concept_section
                    .set_visible(false);
                ui.workspace_ui()
                    .debugger_learning
                    .experiment_section
                    .set_visible(false);
                ui.workspace_ui().debugger_learning.experiment.set_text("");
                ui.workspace_ui()
                    .debugger_learning
                    .line_title
                    .set_text(self.text("Linha 1 · programa"));
                ui.workspace_ui().debugger_learning.explanation.set_text("");
                ui.workspace_ui()
                    .debugger_learning
                    .concept_title
                    .set_text(self.text("Conceito: programa"));
                ui.workspace_ui()
                    .debugger_learning
                    .concept_text
                    .set_text("");
                content_panel::show_learning_problems(
                    &ui.workspace_ui().debugger_learning.problem_list,
                    &ui.workspace_ui().debugger_learning.problem_empty,
                    &[],
                    self.ui_language,
                    None,
                    &ui.workspace_ui().code_buffer,
                    ui.workspace_ui().code_view.upcast_ref(),
                );
            }
            ui.displayed_debugger_learning_hint
                .clone_from(&current_debugger_hint);
        }
        let debugger_analysis_state = if !self.debugging_active {
            "idle"
        } else if self.debugger_snapshot.is_none()
            || self.debugger_document_id != self.active_document_id
        {
            "waiting"
        } else if current_debugger_hint.is_some() {
            "content"
        } else {
            "loading"
        };
        if ui.displayed_debugger_analysis_state != debugger_analysis_state {
            let loading = matches!(debugger_analysis_state, "waiting" | "loading");
            ui.workspace_ui()
                .debugger_learning
                .spinner
                .set_spinning(loading);
            ui.workspace_ui()
                .debugger_learning
                .spinner
                .set_visible(loading);
            if loading {
                ui.workspace_ui()
                    .debugger_learning
                    .loading_label
                    .set_text(self.text(if debugger_analysis_state == "waiting" {
                        "Executando o programa…"
                    } else {
                        "Analisando linha…"
                    }));
            }
            let idle = debugger_analysis_state == "idle";
            ui.workspace_ui()
                .debugger_learning
                .analysis_stack
                .set_visible(!idle);
            if !idle {
                ui.workspace_ui()
                    .debugger_learning
                    .analysis_stack
                    .set_visible_child_name(if debugger_analysis_state == "content" {
                        "content"
                    } else {
                        "loading"
                    });
            }
            ui.displayed_debugger_analysis_state = debugger_analysis_state;
        }
    }
}
