use super::{
    DimensionStyle, LearningHint, LearningSymbol, LearningTopic, TeachingRules,
    assignment_operator, catalog,
};
use crate::languages::model::Language;
use crate::localization::UiLanguage;

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    hint.output_line_break
        .or_else(|| (hint.language.profile().teaching.output_line_break)(hint))
}

pub(crate) fn learning_copy(hint: &LearningHint, language: UiLanguage) -> (String, String, String) {
    let rules = hint.language.profile().teaching;
    if let Some(render) = rules.specialized_copy
        && let Some(copy) = render(hint, language)
    {
        return copy;
    }
    let text = |id: &str| {
        hint.language
            .profile()
            .messages
            .format_id(language.key(), id)
    };
    if let Some([explanation, concept, experiment]) = (rules.loop_copy)(hint) {
        let detail = hint.expression.as_deref().map_or_else(
            || text(explanation),
            |expression| format!("{} `{expression}`.", text(explanation)),
        );
        return (detail, text(concept), text(experiment));
    }
    let has_syntax_error = hint
        .problems
        .iter()
        .any(|problem| problem.kind == crate::features::learning::LearningProblemKind::Syntax);
    let parameters = hint
        .parameters
        .iter()
        .map(|symbol| format_learning_symbol(symbol, hint.language, language, true))
        .collect::<Vec<_>>();
    let parameter_names = hint
        .parameters
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let name = hint.name.as_deref().unwrap_or("?");
    if hint.topic == LearningTopic::LibraryCall
        && let Some(knowledge) = hint
            .call
            .as_ref()
            .and_then(|call| catalog::lookup_library_call(hint.language, call))
    {
        return (
            text(knowledge.explanation),
            text(knowledge.concept),
            text(knowledge.experiment),
        );
    }
    let call_name = hint.call.as_ref().map_or_else(
        || name.to_owned(),
        |call| {
            if rules.module_calls && call.receiver.is_none() && call.arguments.is_empty() {
                return call.member.clone();
            }
            let callee = call.receiver.as_ref().map_or_else(
                || call.member.clone(),
                |receiver| format!("{receiver}.{}", call.member),
            );
            format!("{callee}({})", call.arguments.join(", "))
        },
    );
    if hint
        .call
        .as_ref()
        .is_some_and(|call| call.library.is_some())
        && hint
            .call
            .as_ref()
            .and_then(|call| catalog::lookup_library_call(hint.language, call))
            .is_none()
    {
        return (
            format!(
                "{} `{call_name}`; {}.",
                text("m-1e4a8fe5864433a3"),
                text("m-143d8bd0f5257279")
            ),
            String::new(),
            String::new(),
        );
    }
    let explanation = explanation::explanation(
        hint,
        language,
        rules,
        &text,
        has_syntax_error,
        &parameters,
        name,
        &call_name,
    );
    let concept = concept::concept(hint, rules, &text);
    let experiment = experiment::experiment(hint, rules, &text, name, &parameter_names, &call_name);
    (explanation, concept, experiment)
}

mod concept;
mod experiment;
mod explanation;
mod symbols;
pub(crate) use symbols::format_learning_symbol;
