use super::*;

pub(super) fn expressions(
    hint: &LearningHint,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
    call_name: &str,
    has_syntax_error: bool,
) -> String {
    match hint.topic {
        LearningTopic::Assignment => {
            if let Some(target) = hint.name.as_deref() {
                match hint.expression.as_deref() {
                    Some(expression) => format!(
                        "{} `{}` {} `{expression}` {} `{target}`.",
                        text("m-96468ef0a163717a"),
                        assignment_operator(hint.language),
                        text("m-cb1def7397fe3617"),
                        text("m-77a74c8620737559")
                    ),
                    None => format!(
                        "{} `{}` {} `{target}`.",
                        text("m-96468ef0a163717a"),
                        assignment_operator(hint.language),
                        text("m-ae48cd7f5f45853c")
                    ),
                }
            } else {
                text("m-a54f77a0a8da115d")
            }
        }
        LearningTopic::Call if rules.module_calls => format!(
            "{} `{call_name};` {}.",
            text("m-80862967adbd8a8e"),
            text("m-d0caf629721c2a6c")
        ),
        LearningTopic::Call => format!(
            "{} `{call_name}` {}.",
            text("m-1e4a8fe5864433a3"),
            text("m-abcf65eb9293fc47")
        ),
        LearningTopic::LibraryCall => format!(
            "{} `{call_name}` {}.",
            text("m-1e4a8fe5864433a3"),
            text("m-64eb51a92c1070df")
        ),
        LearningTopic::Import => match hint.name.as_deref() {
            Some(library) => format!(
                "{} `{library}` {}.",
                text("m-0ad60c80f4d98b9d"),
                text("m-b4adf1e22aa0e767")
            ),
            None => text("m-5c7e926fcbfbe149"),
        },
        LearningTopic::Return => match (hint.expression.as_deref(), hint.return_type.as_deref()) {
            (Some(expression), Some(data_type)) => format!(
                "{} `{expression}` {} `{data_type}` {}.",
                text("m-144319826b66a9d7"),
                text("m-5bdb474948473baf"),
                text("m-e29ed69c4f51d95c")
            ),
            (Some(expression), None) => format!(
                "{} `{expression}` {}.",
                text("m-144319826b66a9d7"),
                text("m-e737c8a200cf97ef")
            ),
            (_, Some("vazio")) => text("m-2850b958e08e86b6"),
            (_, Some(data_type)) => format!(
                "{} `{data_type}` {}.",
                text("m-27a3a030da1da4c0"),
                text("m-e29ed69c4f51d95c")
            ),
            _ => text("m-ce67a29ba8c24489"),
        },
        LearningTopic::Program => hint.expression.as_deref().map_or_else(
            || text("m-35b489c3ab30a89a"),
            |line| {
                format!(
                    "{} `{line}` {}.",
                    text("m-f3e4658d412a7f3d"),
                    text("m-54ab347c1ba67418")
                )
            },
        ),
        LearningTopic::Unrecognized if has_syntax_error => text("m-bc13a941ed5ff55d"),
        LearningTopic::Unrecognized => text("m-5c51c4082d3b6735"),
        _ => unreachable!("topic dispatched to its own renderer"),
    }
}
