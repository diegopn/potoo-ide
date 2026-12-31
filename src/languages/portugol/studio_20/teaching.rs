use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    if hint.topic != crate::features::learning::LearningTopic::Output {
        return None;
    }
    potoo_portugol_interpreter::editor_output_line_break(hint.name.as_deref()?)
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: potoo_portugol_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::Count,
    output_line_break,
    ..TeachingRules::DEFAULT
};
