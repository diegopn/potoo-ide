use crate::localization::UiLanguage;

fn tr(language: UiLanguage, source: &'static str) -> &'static str {
    crate::localization::interface_text(language.key(), source)
        .unwrap_or("Translation unavailable.")
}

pub(crate) fn localize_learning_problem(
    problem: &crate::features::learning::LearningProblem,
    language: UiLanguage,
    dialect: crate::languages::model::Language,
) -> (String, Option<String>) {
    use crate::features::learning::{LearningProblemKind, LearningProblemText};

    match &problem.text {
        LearningProblemText::ConstantCondition { always_true } => (
            tr(
                language,
                if *always_true {
                    "A condição é sempre verdadeira; o ramo alternativo pode nunca ser executado."
                } else {
                    "A condição é sempre falsa; o bloco pode nunca ser executado."
                },
            )
            .to_owned(),
            Some(
                tr(
                    language,
                    "Confira se a condição deveria comparar uma variável.",
                )
                .to_owned(),
            ),
        ),
        LearningProblemText::ConstantIndex {
            index,
            name,
            lower_bound,
            upper_bound,
        } => {
            let message = tr(
                language,
                "O índice {value} está fora dos limites de `{name}` ({lower} a {upper}).",
            )
            .replace("{value}", &index.to_string())
            .replace("{name}", name)
            .replace("{lower}", &lower_bound.to_string())
            .replace("{upper}", &upper_bound.to_string());
            (
                message,
                Some(
                    tr(
                        language,
                        "Use um índice entre {lower} e {upper} em `{name}`.",
                    )
                    .replace("{lower}", &lower_bound.to_string())
                    .replace("{upper}", &upper_bound.to_string())
                    .replace("{name}", name),
                ),
            )
        }
        LearningProblemText::InterpreterDiagnostic => {
            if let Some(message) =
                crate::features::diagnostics::localized_message(dialect, &problem.message, language)
            {
                let suggestion = problem.suggestion.as_deref().and_then(|text| {
                    if language == UiLanguage::Portuguese {
                        Some(text.to_owned())
                    } else {
                        translate_interpreter_suggestion(text, language, dialect)
                    }
                });
                return (message, suggestion);
            }
            if language == UiLanguage::Portuguese {
                let message = match problem.message.as_str() {
                    "division by zero" => "divisão por zero".to_owned(),
                    "integer division by zero" => "divisão inteira por zero".to_owned(),
                    _ => problem.message.clone(),
                };
                return (message, problem.suggestion.clone());
            }
            let suggestion = problem.suggestion.as_deref().and_then(|suggestion| {
                translate_interpreter_suggestion(suggestion, language, dialect)
            });
            if let Some(message) =
                translate_interpreter_diagnostic(&problem.message, language, dialect)
            {
                return (message, suggestion);
            }

            let summary = match problem.kind {
                LearningProblemKind::Syntax => "Há um problema de sintaxe nesta linha.",
                LearningProblemKind::Type => {
                    "O interpretador encontrou uma incompatibilidade de tipos nesta linha."
                }
                LearningProblemKind::Runtime => "A execução encontrou um problema nesta linha.",
                LearningProblemKind::StaticAnalysis => "A análise encontrou um aviso nesta linha.",
                LearningProblemKind::Analysis => "A análise não foi concluída para esta linha.",
                LearningProblemKind::Logic => "Índice fora dos limites",
                LearningProblemKind::PossibleLogic => "Possível problema lógico",
            };
            let detail = tr(
                language,
                "Detalhe original do interpretador (português): {message}",
            )
            .replace("{message}", &problem.message);
            (
                tr(language, summary).to_owned(),
                suggestion.or(Some(detail)),
            )
        }
        LearningProblemText::AnalysisIncomplete => (
            tr(
                language,
                "A análise foi interrompida antes de recuperar toda a estrutura do programa.",
            )
            .to_owned(),
            None,
        ),
    }
}

mod translations;
pub(crate) use translations::translate_interpreter_diagnostic;
use translations::translate_interpreter_suggestion;
