use crate::features::learning::{DimensionStyle, LearningHint, LearningTopic, TeachingRules};

fn loop_copy(hint: &LearningHint) -> Option<[&'static str; 3]> {
    if hint.topic != LearningTopic::Loop {
        return None;
    }
    let name = hint.name.as_deref().unwrap_or_default().to_uppercase();
    let texts = match name.as_str() {
        "FAIRE" => [
            "m-239100ba659cc359",
            "m-90c4e1931d80fee0",
            "m-953ffd4ccff7ed64",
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
    assignment_operator: potoo_lse_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::Default,
    output_line_break_at: Some(potoo_lse_interpreter::editor_output_line_break),
    loop_copy,
    ..TeachingRules::DEFAULT
};

#[cfg(test)]
mod tests {
    use crate::features::learning::{LearningTopic, learning_hint};
    use crate::languages::model::Language;

    #[test]
    fn output_explanations_use_the_native_format() {
        for (statement, expected) in [
            ("AFFICHER 42", Some(true)),
            ("AFFICHER [U] 42", Some(false)),
            ("AFFICHER [/]", None),
        ] {
            let source = format!("10 {statement}\n20 TERMINER");
            let hint = learning_hint(&source, 1, Language::Lse);
            assert_eq!(hint.topic, LearningTopic::Output, "{statement}");
            assert_eq!(hint.output_line_break, expected, "{statement}");
        }
    }
}
