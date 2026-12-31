use super::*;

pub(super) fn control_flow(
    hint: &LearningHint,
    text: &impl Fn(&str) -> String,
    name: &str,
) -> String {
    match hint.topic {
        LearningTopic::Decision if hint.name.as_deref() == Some("escolha") => format!(
            "{} `{name}` {}.",
            text("m-b0b634c7069d6701"),
            text("m-fe8a71075f92a2de")
        ),
        LearningTopic::Decision => match (hint.name.as_deref(), hint.expression.as_deref()) {
            (Some(command), Some(expression)) => format!(
                "{} “{expression}” {} `{command}` {}",
                text("m-0b57be45c420f9c8"),
                text("m-20c3f4b1c0722d78"),
                text("m-01468f270b17b739")
            ),
            (_, Some(expression)) => format!(
                "{} “{expression}” {}",
                text("m-0b57be45c420f9c8"),
                text("m-6eaed59cf0e64485")
            ),
            _ => text("m-8a193d9b5b1c6ce0"),
        },
        LearningTopic::Loop => match hint
            .name
            .as_deref()
            .and_then(|name| name.split_whitespace().next())
        {
            Some("enquanto" | "mientras" | "while") => match hint.expression.as_deref() {
                Some(expression) => format!(
                    "{} `{name}` {} `{expression}` {}.",
                    text("m-99d63bbac8f0c50c"),
                    text("m-b2ebe302741d39c1"),
                    text("m-a512165f045f6ca2")
                ),
                None => format!(
                    "{} `{name}` {}.",
                    text("m-99d63bbac8f0c50c"),
                    text("m-5807fc3638cf67d0")
                ),
            },
            Some("repetir" | "repeat") => match hint.expression.as_deref() {
                Some(expression) => format!(
                    "{} `{name}` {} `{expression}` {}.",
                    text("m-99d63bbac8f0c50c"),
                    text("m-7e493f5ca5f22b91"),
                    text("m-2a1be26f1c3fbcf1")
                ),
                None => format!(
                    "{} `{name}` {}.",
                    text("m-99d63bbac8f0c50c"),
                    text("m-7c70233bbda305ab")
                ),
            },
            Some("repita" | "faca") => format!(
                "{} `{name}` {}.",
                text("m-99d63bbac8f0c50c"),
                text("m-7c70233bbda305ab")
            ),
            Some("para" | "desde" | "for") => format!(
                "{} `{name}` {}.",
                text("m-99d63bbac8f0c50c"),
                text("m-c6e023dbd929fe5f")
            ),
            _ => text("m-053b6f824358856e"),
        },

        _ => unreachable!("topic dispatched to its own renderer"),
    }
}
