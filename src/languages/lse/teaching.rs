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
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &[],
        false_literals: &[],
        declaration_prefixes: &[],
        condition_starts: &[],
        condition_ends: &[],
        loop_starts: &[],
        repeat_starts: &[],
        repeat_ends: &[],
        loop_ends: &[],
        return_starts: &[],
    },
    assignment_syntax: AssignmentSyntax::Alternatives(&["←", "<-", "_"]),
    prefix_expression: true,
    prepare_statement: Some(|_, _, statement| {
        Some(
            statement
                .trim_start()
                .trim_start_matches('?')
                .trim_start()
                .split_once(char::is_whitespace)
                .map_or(statement, |(_, body)| body.trim_start())
                .to_owned(),
        )
    }),
    condition: Some(|line| crate::features::learning::context::profile_clause(line, &["ALORS"])),
    loop_condition: Some(|_| None),

    assignment_operator: "←",
    dimensions: DimensionStyle::Default,
    output_line_break,
    loop_copy,
    ..TeachingRules::DEFAULT
};
