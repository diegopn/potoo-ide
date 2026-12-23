use crate::features::learning::AssignmentSyntax;
use crate::features::learning::{DimensionStyle, LearningHint, LearningTopic, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    (hint.topic == LearningTopic::Output && hint.name.is_some()).then_some(true)
}

fn loop_copy(hint: &LearningHint) -> Option<[&'static str; 3]> {
    if hint.topic != LearningTopic::Loop {
        return None;
    }
    let name = hint.name.as_deref().unwrap_or_default().to_uppercase();
    let texts = match name.as_str() {
        "FOR" => [
            "m-960da34e409284dc",
            "m-446ebace69a864aa",
            "m-953ffd4ccff7ed64",
        ],
        "REPEAT" => [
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
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &["true"],
        false_literals: &["false"],
        declaration_prefixes: &[],
        condition_starts: &["if "],
        condition_ends: &[" then"],
        loop_starts: &["while"],
        repeat_starts: &["repeat"],
        repeat_ends: &["until"],
        loop_ends: &[" do", " {"],
        return_starts: &["return"],
    },
    assignment_syntax: AssignmentSyntax::Alternatives(&["←", "<-"]),
    prefix_expression: true,
    condition: Some(|line| {
        if line
            .trim_start()
            .to_ascii_uppercase()
            .starts_with("CASE OF ")
        {
            line.trim_start()[8..].trim().to_owned()
        } else {
            crate::features::learning::context::profile_clause(line, &["THEN", "OF"])
        }
    }),
    loop_condition: Some(|line| {
        if line
            .split_whitespace()
            .next()?
            .eq_ignore_ascii_case("WHILE")
        {
            crate::features::learning::context::nonempty(
                &crate::features::learning::context::profile_clause(line, &["FAIRE"]),
            )
        } else {
            None
        }
    }),

    assignment_operator: "←",
    dimensions: DimensionStyle::Default,
    output_line_break,
    loop_copy,
    ..TeachingRules::DEFAULT
};
