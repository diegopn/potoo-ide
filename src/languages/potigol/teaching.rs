use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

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
    assignment_operator: ":=",
    dimensions: DimensionStyle::Default,
    output_line_break,
    input_description,
    ..TeachingRules::DEFAULT
};
