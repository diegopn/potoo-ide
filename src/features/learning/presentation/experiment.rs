use super::*;

pub(super) fn experiment(
    hint: &LearningHint,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
    name: &str,
    parameter_names: &str,
    call_name: &str,
) -> String {
    match hint.topic {
        LearningTopic::Function | LearningTopic::Procedure => {
            experiment_routine(hint, rules, text, name, parameter_names)
        }
        LearningTopic::Decision | LearningTopic::Loop => experiment_control(hint, text),
        LearningTopic::Input | LearningTopic::Output => experiment_io(hint, text, name),
        LearningTopic::Variable | LearningTopic::Assignment => experiment_value(hint, text),
        LearningTopic::Call
        | LearningTopic::Import
        | LearningTopic::LibraryCall
        | LearningTopic::Program
        | LearningTopic::Return
        | LearningTopic::Unrecognized => experiment_other(hint, rules, text, call_name),
    }
}

fn experiment_routine(
    hint: &LearningHint,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
    name: &str,
    parameter_names: &str,
) -> String {
    match hint.topic {
        LearningTopic::Function
            if (hint.return_type.as_deref() == Some("vazio")
                || (rules.implicit_void && hint.return_type.is_none()))
                && !hint.parameters.is_empty() =>
        {
            format!(
                "{} `{name}` {} `{parameter_names}` {}.",
                text("m-66f56edcbe23360f"),
                text("m-47cb920b6459fa13"),
                text("m-01a3237b1e460bd4")
            )
        }
        LearningTopic::Function if !hint.parameters.is_empty() => format!(
            "{} `{name}` {} `{parameter_names}` {}.",
            text("m-66f56edcbe23360f"),
            text("m-47cb920b6459fa13"),
            text("m-7aa8c30f57b8a307")
        ),
        LearningTopic::Function
            if hint.return_type.as_deref() == Some("vazio")
                || (rules.implicit_void && hint.return_type.is_none()) =>
        {
            text("m-691a2581052cfbba")
        }
        LearningTopic::Procedure if !hint.parameters.is_empty() => format!(
            "{} `{parameter_names}` {} `{name}` {}.",
            text("m-ba40124b00718f25"),
            text("m-6a34f6eadca9ee89"),
            text("m-bbe406d0e4f6aecb")
        ),
        LearningTopic::Procedure => String::new(),
        LearningTopic::Function => text("m-865513aae4cb9aea"),
        _ => unreachable!("experiment topic routed to the wrong group"),
    }
}

fn experiment_control(hint: &LearningHint, text: &impl Fn(&str) -> String) -> String {
    match hint.topic {
        LearningTopic::Decision if hint.name.as_deref() == Some("escolha") => {
            text("m-c78d7e47ccbd86eb")
        }
        LearningTopic::Decision => match (&hint.expression, &hint.experiment_expression) {
            (Some(current), Some(changed)) => format!(
                "{} “{current}” {} “{changed}” {}",
                text("m-8336561ec0d075de"),
                text("m-779b5a19564f32b6"),
                text("m-ea77072c564c7bfe")
            ),
            _ => text("m-ab02810232d7f990"),
        },
        LearningTopic::Loop
            if hint
                .name
                .as_deref()
                .and_then(|name| name.split_whitespace().next())
                .is_some_and(|name| matches!(name, "repita" | "faca")) =>
        {
            text("m-e03c73f32822a9c1")
        }
        LearningTopic::Loop
            if hint
                .name
                .as_deref()
                .and_then(|name| name.split_whitespace().next())
                == Some("para") =>
        {
            text("m-e9f743eea991749f")
        }
        LearningTopic::Loop => match hint.expression.as_deref() {
            Some(current) => match hint.experiment_expression.as_deref() {
                Some(changed) => format!(
                    "{} `{current}` {} `{changed}` {}.",
                    text("m-8336561ec0d075de"),
                    text("m-779b5a19564f32b6"),
                    text("m-ed108e2cc51007cf")
                ),
                None => format!(
                    "{} `{current}` {}.",
                    text("m-b6091b335fb2374c"),
                    text("m-ed108e2cc51007cf")
                ),
            },
            None => text("m-42eaecf60cdc5a0f"),
        },
        _ => unreachable!("experiment topic routed to the wrong group"),
    }
}

fn experiment_io(hint: &LearningHint, text: &impl Fn(&str) -> String, name: &str) -> String {
    match hint.topic {
        LearningTopic::Input => hint.target.as_deref().map_or_else(
            || text("m-414493cb1c314af6"),
            |target| {
                format!(
                    "{} `{target}` {}.",
                    text("m-068389cb25a0ac2e"),
                    text("m-bc7945b0374d6c53")
                )
            },
        ),
        LearningTopic::Output => match (hint.expression.as_deref(), output_line_break(hint)) {
            (Some(expression), Some(true)) => format!(
                "{} `{expression}` {} {}.",
                text("m-9b04fb6f97ad7448"),
                text("m-9a0e2841c0dc908c"),
                text("m-88a608a1343fb909")
            ),
            (Some(expression), Some(false)) => format!(
                "{} `{expression}` {} {}.",
                text("m-9b04fb6f97ad7448"),
                text("m-9a0e2841c0dc908c"),
                text("m-e2b3f691bca011ab")
            ),
            (Some(expression), None) => {
                format!(
                    "{} `{expression}` {}.",
                    text("m-9b04fb6f97ad7448"),
                    text("m-0cb8a0db749de9ca")
                )
            }
            (None, _) => format!(
                "{} `{name}` {}.",
                text("m-0395793d05f974f4"),
                text("m-fa00c0fc66040b4d")
            ),
        },
        _ => unreachable!("experiment topic routed to the wrong group"),
    }
}

fn experiment_value(hint: &LearningHint, text: &impl Fn(&str) -> String) -> String {
    match hint.topic {
        LearningTopic::Variable => {
            match hint.variables.iter().find(|variable| !variable.is_constant) {
                Some(variable) => {
                    if !variable.dimensions.is_empty() {
                        format!(
                            "{} `{}` {}.",
                            text("m-75f028f406f5b4a0"),
                            variable.name,
                            text("m-2db6b0a59ef77ec0")
                        )
                    } else if variable.initializer.is_some() {
                        format!(
                            "{} `{}` {}.",
                            text("m-c2bcac6e353eb119"),
                            variable.name,
                            text("m-0f08b8d988f03663")
                        )
                    } else {
                        format!(
                            "{} `{}` {}.",
                            text("m-a44bb5acc3f96fdc"),
                            variable.name,
                            text("m-a02ef5aa1c88432f")
                        )
                    }
                }
                None if hint.variables.is_empty() => text("m-2e28db27da76175f"),
                None => String::new(),
            }
        }
        LearningTopic::Assignment => match (hint.expression.as_deref(), hint.name.as_deref()) {
            (Some(expression), Some(target)) => format!(
                "{} `{expression}` {} `{target}`.",
                text("m-9b04fb6f97ad7448"),
                text("m-3631dbd215c5bf08")
            ),
            (_, Some(target)) => format!("{} `{target}`.", text("m-91cf8658aebe0064")),
            _ => text("m-fdc0ae1a494e57cc"),
        },
        _ => unreachable!("experiment topic routed to the wrong group"),
    }
}

fn experiment_other(
    hint: &LearningHint,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
    call_name: &str,
) -> String {
    match hint.topic {
        LearningTopic::Call if rules.module_calls => format!(
            "{} `{call_name}` {}.",
            text("m-bcb467d0032a58f1"),
            text("m-0fc829bde4545e72")
        ),
        LearningTopic::Call
            if hint
                .call
                .as_ref()
                .is_some_and(|call| !call.arguments.is_empty()) =>
        {
            format!(
                "{} `{call_name}` {}.",
                text("m-5d7425830d36c938"),
                text("m-446c5e4165ec613a")
            )
        }
        LearningTopic::Call
        | LearningTopic::Import
        | LearningTopic::LibraryCall
        | LearningTopic::Program => String::new(),
        LearningTopic::Return => hint.expression.as_deref().map_or_else(
            || text("m-6c05e51f196a716b"),
            |expression| {
                format!(
                    "{} `{expression}` {}.",
                    text("m-1c355f3ab0e8f17e"),
                    text("m-f03ec9c6e8ce0b31")
                )
            },
        ),
        LearningTopic::Unrecognized => String::new(),
        _ => unreachable!("experiment topic routed to the wrong group"),
    }
}
