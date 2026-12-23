use super::*;

pub(super) fn input_output(
    hint: &LearningHint,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
    name: &str,
) -> String {
    match hint.topic {
        LearningTopic::Input => {
            let command = hint
                .call
                .as_ref()
                .map(|call| call.member.as_str())
                .or(hint.name.as_deref());
            if let Some(description) = command.and_then(rules.input_description) {
                let target = hint.target.as_deref().map_or_else(String::new, |target| {
                    format!(" {} `{target}`", text("m-7b2205760d540692"))
                });
                format!(
                    "{} `{}` {}{target}.",
                    text("m-1e4a8fe5864433a3"),
                    command.unwrap_or("leia"),
                    text(description)
                )
            } else if rules.plain_input_call {
                let target = hint.target.as_deref().map_or_else(String::new, |target| {
                    format!(" {} `{target}`", text("m-7b2205760d540692"))
                });
                format!(
                    "{} `{}` {}{target}.",
                    text("m-1e4a8fe5864433a3"),
                    command.unwrap_or("leia"),
                    text("m-e6e769111cf9cd7e")
                )
            } else if let Some(command) = command {
                match hint.target.as_deref() {
                    Some(target) => format!(
                        "{} `{command}` {} `{target}`.",
                        text("m-80862967adbd8a8e"),
                        text("m-6b8d3c76f34a1c0c")
                    ),
                    None => format!(
                        "{} `{command}` {}.",
                        text("m-80862967adbd8a8e"),
                        text("m-0facb5ced3e6b68f")
                    ),
                }
            } else {
                text("m-5bd97bccc6dc198f")
            }
        }
        LearningTopic::Output => match (hint.expression.as_deref(), output_line_break(hint)) {
            (Some(expression), Some(line_break)) => format!(
                "{} `{name}` {} `{expression}` {}.",
                text("m-b0b634c7069d6701"),
                text("m-4241fdce1e56f616"),
                text(if line_break {
                    "m-418402c542e3e23d"
                } else {
                    "m-6ffe156d5605974f"
                })
            ),
            (Some(expression), None) => format!(
                "{} `{name}` {} `{expression}`.",
                text("m-b0b634c7069d6701"),
                text("m-4241fdce1e56f616")
            ),
            (None, Some(line_break)) => format!(
                "{} `{name}` {}.",
                text("m-b0b634c7069d6701"),
                text(if line_break {
                    "m-7ffd0b164951a500"
                } else {
                    "m-72b9cf5c482726c8"
                })
            ),
            (None, None) => text("m-05e0329cec56e38e"),
        },

        _ => unreachable!("topic dispatched to its own renderer"),
    }
}
