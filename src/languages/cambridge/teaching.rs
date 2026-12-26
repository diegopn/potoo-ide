use crate::features::learning::AssignmentSyntax;
use crate::features::learning::{DimensionStyle, LearningHint, LearningTopic, TeachingRules};
use crate::localization::UiLanguage;

fn structure_copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    if hint.topic != LearningTopic::Unrecognized {
        return None;
    }
    let (description, group) = match hint.name.as_deref()? {
        "class" => ("m-7c4a000000000001", 0),
        "type" => ("m-7c4a000000000002", 1),
        "openfile" => ("m-7c4a000000000003", 2),
        "readfile" => ("m-7c4a000000000004", 2),
        "writefile" => ("m-7c4a000000000005", 2),
        "closefile" => ("m-7c4a000000000006", 2),
        "seek" => ("m-7c4a000000000007", 2),
        "getrecord" => ("m-7c4a000000000008", 2),
        "putrecord" => ("m-7c4a000000000009", 2),
        _ => return None,
    };
    let (concept, experiment) = match group {
        0 => ("m-7c4a00000000000a", "m-7c4a00000000000d"),
        1 => ("m-7c4a00000000000b", "m-7c4a00000000000e"),
        _ => ("m-7c4a00000000000c", "m-7c4a00000000000f"),
    };
    let messages = &super::messages::MESSAGES;
    Some((
        messages.format_id(language.key(), description),
        messages.format_id(language.key(), concept),
        messages.format_id(language.key(), experiment),
    ))
}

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
    specialized_copy: Some(structure_copy),
    dimensions: DimensionStyle::Default,
    output_line_break,
    loop_copy,
    ..TeachingRules::DEFAULT
};
