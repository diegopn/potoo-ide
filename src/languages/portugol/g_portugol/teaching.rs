use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    match hint.name.as_deref() {
        Some("imprima") => Some(true),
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
        return_starts: &["retorne", "retorna"],
    },
    assignment_operator: ":=",
    dimensions: DimensionStyle::Count,
    output_line_break,
    implicit_void: true,
    plain_input_call: true,
    ..TeachingRules::DEFAULT
};
