use super::*;

pub(super) fn explanation(
    hint: &LearningHint,
    language: UiLanguage,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
    has_syntax_error: bool,
    parameters: &[String],
    name: &str,
    call_name: &str,
) -> String {
    match hint.topic {
        LearningTopic::Function | LearningTopic::Procedure | LearningTopic::Variable => {
            declarations::declarations(
                hint,
                language,
                rules,
                text,
                has_syntax_error,
                parameters,
                name,
            )
        }
        LearningTopic::Decision | LearningTopic::Loop => {
            control_flow::control_flow(hint, text, name)
        }
        LearningTopic::Input | LearningTopic::Output => {
            input_output::input_output(hint, rules, text, name)
        }
        _ => expressions::expressions(hint, rules, text, call_name, has_syntax_error),
    }
}

mod control_flow;
mod declarations;
mod expressions;
mod input_output;
