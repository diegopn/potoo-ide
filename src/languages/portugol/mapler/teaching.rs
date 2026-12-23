use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    match hint.name.as_deref() {
        Some("escrever") => Some(true),
        _ => None,
    }
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &["verdadeiro"],
        false_literals: &["falso"],
        declaration_prefixes: &[],
        condition_starts: &["se ", "escolha "],
        condition_ends: &[" então", " entao"],
        loop_starts: &["enquanto"],
        repeat_starts: &["repetir"],
        repeat_ends: &["até", "ate"],
        loop_ends: &[" faça", " faca", " {"],
        return_starts: &["retorne"],
    },
    assignment_operator: "<-",
    dimensions: DimensionStyle::Default,
    output_line_break,
    module_calls: true,
    ..TeachingRules::DEFAULT
};
