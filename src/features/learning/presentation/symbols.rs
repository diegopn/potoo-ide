use super::*;

pub(crate) fn format_learning_symbol(
    symbol: &LearningSymbol,
    dialect: Language,
    ui_language: UiLanguage,
    parameter: bool,
) -> String {
    let text = |id: &str| dialect.profile().messages.format_id(ui_language.key(), id);
    let dimensions = format_dimensions(symbol, dialect.profile().teaching.dimensions, &text);
    let type_explanation = format_type_explanation(&symbol.type_name, &text);
    let role = if parameter {
        String::new()
    } else if symbol.is_constant {
        text("m-2d1470b878e160e2")
    } else {
        text("m-e81e76a05b22b0da")
    };
    let reference = if symbol.by_reference {
        format!("; {}", text("m-bdc62ff0966de0d6"))
    } else {
        String::new()
    };
    let initial = symbol
        .initializer
        .as_ref()
        .map_or_else(String::new, |value| {
            format!("; {} `{value}`", text("m-82cc4146993c76fe"))
        });
    if symbol.is_constant && symbol.type_name == "?" && !parameter {
        return format!(
            "`{}` {}{}.",
            symbol.name,
            text("m-910508657b7f0537"),
            initial
        );
    }
    if parameter {
        if symbol.type_name == "?" {
            return format!("`{}`{}", symbol.name, reference);
        }
        format!(
            "`{}`: `{}`{}{}{}{}",
            symbol.name, symbol.type_name, type_explanation, dimensions, reference, initial
        )
    } else if symbol.type_name == "não especificado" {
        format!(
            "`{}` {}{}{}.",
            symbol.name,
            text("m-7ce81f65f6aed45f"),
            dimensions,
            initial
        )
    } else {
        format!(
            "`{}` {} `{}`{}{}{}{}.",
            symbol.name,
            role,
            symbol.type_name,
            type_explanation,
            if symbol.is_constant {
                format!("; {}", text("m-37a049ecafd2e499"))
            } else {
                format!("; {}", text("m-dc7e44626bb01e2e"))
            },
            dimensions,
            initial
        )
    }
}

fn format_dimensions(
    symbol: &LearningSymbol,
    style: DimensionStyle,
    text: &impl Fn(&str) -> String,
) -> String {
    if style == DimensionStyle::OneBased && !symbol.dimensions.is_empty() {
        let bounds = symbol
            .dimensions
            .iter()
            .map(
                |dimension| match (dimension.lower_bound, dimension.upper_bound) {
                    (Some(lower), Some(upper)) => {
                        format!("{lower} {} {upper}", text("m-54e3888420f03628"))
                    }
                    _ => "?".to_owned(),
                },
            )
            .collect::<Vec<_>>()
            .join(", ");
        let label = if symbol.dimensions.len() == 1 {
            text("m-1a9e0260d8bfea4d")
        } else {
            text("m-dcf76e73e17f0af7")
        };
        if symbol.dimensions.len() == 1 {
            format!(", {label} {bounds}")
        } else {
            format!(", {label} [{bounds}]")
        }
    } else {
        match symbol.dimensions.len() {
            0 => String::new(),
            1 => {
                let dimension = symbol.dimensions[0];
                match (style, dimension.lower_bound, dimension.upper_bound) {
                    (DimensionStyle::Inclusive, Some(lower), Some(upper)) => format!(
                        "; {} {lower} {} {upper}",
                        text("m-1a9e0260d8bfea4d"),
                        text("m-54e3888420f03628")
                    ),
                    (DimensionStyle::Count, Some(lower), Some(upper)) => format!(
                        "; {} {} {} {}",
                        text("m-97a26679ede0a56c"),
                        upper.saturating_sub(lower).saturating_add(1),
                        text("m-8f2578e25b951663"),
                        format!("{lower} {} {upper}", text("m-54e3888420f03628"))
                    ),
                    _ => format!("; {}", text("m-b16038b711e80f4d")),
                }
            }
            dimensions => format!(
                "; {} {dimensions} {}",
                text("m-dcf76e73e17f0af7"),
                text("m-c99828c8c5316eab")
            ),
        }
    }
}

fn format_type_explanation(type_name: &str, text: &impl Fn(&str) -> String) -> String {
    let normalized_type_name = type_name.to_lowercase();
    match normalized_type_name.as_str() {
        "cadeia" | "chaine" | "string" => format!(" ({})", text("m-2f484ae5a4aeb05b")),
        "ακεραιες" | "integer" | "entier" | "nombre_entier" => {
            format!(" ({})", text("m-7cb229464b0408a9"))
        }
        "πραγματικες" | "nombre" => {
            format!(" ({})", text("m-f0b93129113269fa"))
        }
        "λογικες" | "boolean" | "booleen" => {
            format!(" ({})", text("m-a5c31b429eacf275"))
        }
        "χαρακτηρες" | "char" => format!(" ({})", text("m-516505fffc5e336b")),
        "texto" => format!(" ({})", text("m-2f484ae5a4aeb05b")),
        "literal" => format!(" ({})", text("m-2f484ae5a4aeb05b")),
        "inteiro" => format!(" ({})", text("m-7cb229464b0408a9")),
        "real" => format!(" ({})", text("m-f0b93129113269fa")),
        "logico" | "lógico" => format!(" ({})", text("m-a5c31b429eacf275")),
        "caracter" | "caractere" => format!(" ({})", text("m-516505fffc5e336b")),
        _ => String::new(),
    }
}
