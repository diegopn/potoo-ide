use crate::features::learning::{DimensionStyle, LearningHint, LearningTopic, TeachingRules};
use crate::localization::UiLanguage;

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    match hint.name.as_deref() {
        Some("escreva") => Some(true),
        Some("imprima") => Some(false),
        _ => None,
    }
}

fn input_description(command: &str) -> Option<&'static str> {
    match command {
        "leia_inteiro" => Some("m-a03a82ff9a2f7d60"),
        "leia_real" | "leia_numero" | "leia_número" => Some("m-96fbf359f059553a"),
        "leia_texto" => Some("m-20a6a58887cedf10"),
        "leia_caractere" => Some("m-28117b3791e20510"),
        "leia_logico" => Some("m-c146a681785a69be"),
        "leia_inteiros" => Some("m-3186f2db5be519a0"),
        "leia_reais" | "leia_numeros" | "leia_números" => Some("m-c52b68cb837d2e52"),
        "leia_textos" => Some("m-9660e42362625260"),
        _ => None,
    }
}

fn structure_copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    let ids = match (hint.topic, hint.name.as_deref()) {
        (LearningTopic::Decision, Some("caso")) => [
            "m-8d6b110000000001",
            "m-8d6b110000000002",
            "m-8d6b110000000003",
        ],
        (LearningTopic::Loop, Some("gere")) => [
            "m-8d6b110000000004",
            "m-8d6b110000000005",
            "m-8d6b110000000006",
        ],
        _ => return None,
    };
    let messages = &super::messages::MESSAGES;
    Some((
        messages.format_id(language.key(), ids[0]),
        messages.format_id(language.key(), ids[1]),
        messages.format_id(language.key(), ids[2]),
    ))
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &["verdadeiro"],
        false_literals: &["falso"],
        declaration_prefixes: &["var ", "var\t"],
        condition_starts: &["se "],
        condition_ends: &[" então", " entao"],
        loop_starts: &["enquanto"],
        repeat_starts: &["repita"],
        repeat_ends: &["até", "ate"],
        loop_ends: &[" faça", " faca", " {"],
        return_starts: &["retorne", "retorna"],
    },
    specialized_copy: Some(structure_copy),
    assignment_operator: ":=",
    dimensions: DimensionStyle::Default,
    output_line_break,
    input_description,
    ..TeachingRules::DEFAULT
};
