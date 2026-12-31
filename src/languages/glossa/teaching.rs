use crate::features::learning::{DimensionStyle, LearningHint, LearningTopic, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    if hint.topic != crate::features::learning::LearningTopic::Output {
        return None;
    }
    potoo_glossa_interpreter::editor_output_line_break(hint.name.as_deref()?)
}

fn loop_copy(hint: &LearningHint) -> Option<[&'static str; 3]> {
    if hint.topic != LearningTopic::Loop {
        return None;
    }
    let name = hint.name.as_deref().unwrap_or_default().to_uppercase();
    let texts = match name.as_str() {
        "ΓΙΑ" => [
            "m-960da34e409284dc",
            "m-446ebace69a864aa",
            "m-953ffd4ccff7ed64",
        ],
        "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" => [
            "m-1207c6f0250abbbc",
            "m-567b4c07d62a5b39",
            "m-e03c73f32822a9c1",
        ],
        _ => [
            "m-74843d16529c6511",
            "m-cbbd6f723ddaede7",
            "m-ab02810232d7f990",
        ],
    };
    Some(texts)
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    check_constants: false,

    assignment_operator: potoo_glossa_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::OneBased,
    output_line_break,
    specialized_copy: Some(super::learning_copy::copy),
    loop_copy,
    ..TeachingRules::DEFAULT
};
