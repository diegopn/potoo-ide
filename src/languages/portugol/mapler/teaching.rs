use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    match hint.name.as_deref() {
        Some("escrever") => Some(true),
        _ => None,
    }
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: "<-",
    dimensions: DimensionStyle::Default,
    output_line_break,
    module_calls: true,
    ..TeachingRules::DEFAULT
};
