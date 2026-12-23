use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    match hint.name.as_deref() {
        Some("escreva") => Some(false),
        _ => None,
    }
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: "=",
    dimensions: DimensionStyle::Count,
    output_line_break,
    ..TeachingRules::DEFAULT
};
