use super::*;

pub(super) fn declarations(
    hint: &LearningHint,
    language: UiLanguage,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
    has_syntax_error: bool,
    parameters: &[String],
    name: &str,
) -> String {
    match hint.topic {
        LearningTopic::Function => {
            if has_syntax_error && hint.name.is_none() {
                text("m-26e02c4caf237f42")
            } else {
                let params = if parameters.is_empty() {
                    text("m-f1542eb1eeb29b33")
                } else {
                    parameters.join(", ")
                };
                let declaration = format!(
                    "{} `{name}` {} {params}",
                    text("m-340e8e795efd509e"),
                    text("m-cf1d430013cd05d5")
                );
                match hint.return_type.as_deref() {
                    Some("vazio") => format!("{declaration}. {}", text("m-500ab846645bbf6f")),
                    Some(return_type @ "literal") if rules.implicit_void => {
                        format!(
                            "{declaration}. {} `{return_type}`. {}",
                            text("m-6bdb806d75128673"),
                            text("m-f6c1e7aad7cc4ddd")
                        )
                    }
                    Some(return_type) => format!(
                        "{declaration}. {} `{return_type}`.{}",
                        text("m-6bdb806d75128673"),
                        if return_type == "cadeia" {
                            format!(" {}", text("m-fd43388c72a16e4e"))
                        } else {
                            String::new()
                        }
                    ),
                    None if rules.implicit_void => {
                        format!("{declaration}. {}", text("m-bc3797516cecdb5b"))
                    }
                    None => format!("{declaration}. {}", text("m-01f4afe7f7666c9f")),
                }
            }
        }
        LearningTopic::Procedure => {
            if has_syntax_error && hint.name.is_none() {
                text("m-96d14e50df57a2bf")
            } else {
                let params = if parameters.is_empty() {
                    text("m-f1542eb1eeb29b33")
                } else {
                    parameters.join(", ")
                };
                format!(
                    "{} `{name}` {} {params}. {}",
                    text("m-1e11862835b0387f"),
                    text("m-cf1d430013cd05d5"),
                    text("m-fc52f54eae9a3b99")
                )
            }
        }
        LearningTopic::Variable => {
            if hint.variables.is_empty() {
                text("m-b688cd5389cd07ef")
            } else {
                hint.variables
                    .iter()
                    .map(|symbol| format_learning_symbol(symbol, hint.language, language, false))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }

        _ => unreachable!("topic dispatched to its own renderer"),
    }
}
