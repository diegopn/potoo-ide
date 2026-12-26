use crate::features::learning::AssignmentSyntax;
use crate::features::learning::{DimensionStyle, LearningHint, LearningTopic, TeachingRules};
use crate::localization::UiLanguage;

fn graphics_copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    if hint.topic != LearningTopic::Call {
        return None;
    }
    let name = hint.name.as_deref()?;
    let explanation = if name == "TRACER_POINT" || name.starts_with("TRACER_POINT_") {
        "m-7f143c926ad5e101"
    } else if name == "TRACER_SEGMENT" || name.starts_with("TRACER_SEGMENT_") {
        "m-7f143c926ad5e102"
    } else if name == "EFFACER_GRAPHIQUE" {
        "m-7f143c926ad5e103"
    } else if name == "PAUSE" {
        "m-7f143c926ad5e104"
    } else {
        return None;
    };
    let messages = &super::messages::MESSAGES;
    Some((
        messages.format_id(language.key(), explanation),
        messages.format_id(language.key(), "m-7f143c926ad5e105"),
        messages.format_id(language.key(), "m-7f143c926ad5e106"),
    ))
}

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    match hint.name.as_deref() {
        Some("AFFICHER*") => Some(true),
        Some("AFFICHERCALCUL*") => Some(true),
        Some("AFFICHER") => Some(false),
        Some("AFFICHERCALCUL") => Some(false),
        _ => None,
    }
}

fn loop_copy(hint: &LearningHint) -> Option<[&'static str; 3]> {
    if hint.topic != LearningTopic::Loop {
        return None;
    }
    let name = hint.name.as_deref().unwrap_or_default().to_uppercase();
    let texts = match name.as_str() {
        "POUR" => [
            "m-960da34e409284dc",
            "m-446ebace69a864aa",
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
    assignment_syntax: AssignmentSyntax::CaseInsensitive(" PREND_LA_VALEUR "),
    prefix_expression: true,
    condition: Some(|line| crate::features::learning::context::profile_clause(line, &["ALORS"])),
    loop_condition: Some(|line| {
        if line
            .split_whitespace()
            .next()?
            .eq_ignore_ascii_case("TANT_QUE")
        {
            crate::features::learning::context::nonempty(
                &crate::features::learning::context::profile_clause(line, &["FAIRE"]),
            )
        } else {
            None
        }
    }),

    assignment_operator: " PREND_LA_VALEUR ",
    dimensions: DimensionStyle::Default,
    output_line_break,
    loop_copy,
    specialized_copy: Some(graphics_copy),
    ..TeachingRules::DEFAULT
};
