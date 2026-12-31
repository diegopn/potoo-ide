use super::*;

pub(super) fn concept(
    hint: &LearningHint,
    rules: &TeachingRules,
    text: &impl Fn(&str) -> String,
) -> String {
    match hint.topic {
        LearningTopic::Function => match hint.return_type.as_deref() {
            Some("vazio") => text("m-4979467524614880"),
            Some("cadeia") => text("m-a0a66d216918f2b6"),
            Some("literal") if rules.implicit_void => text("m-3305d3816071c7b8"),
            Some(return_type) => format!(
                "{} `{return_type}`. {}",
                text("m-ffac4b3fbfad5f7f"),
                text("m-9c8f076eff304565")
            ),
            None if rules.implicit_void => text("m-ea0010d62a50865c"),
            None => text("m-50e07c87b2a661d7"),
        },
        LearningTopic::Procedure => text("m-8fe74495060e2d28"),
        LearningTopic::Variable => text("m-16af2c8dd094c195"),
        LearningTopic::Assignment => text("m-a3764a45902f22ca"),
        LearningTopic::Call if rules.module_calls => text("m-a3de3ac92b077c10"),
        LearningTopic::Call => text("m-7b4d6538cac03d7b"),
        LearningTopic::LibraryCall => text("m-ea7169101055e2fb"),
        LearningTopic::Import => text("m-620b08ff5580d305"),
        LearningTopic::Return => text("m-cf05ac8bfea87238"),
        LearningTopic::Decision if hint.name.as_deref() == Some("escolha") => {
            text("m-81516c61533a8f87")
        }
        LearningTopic::Decision => text("m-1bdd4fd402f560b3"),
        LearningTopic::Loop
            if hint
                .name
                .as_deref()
                .and_then(|name| name.split_whitespace().next())
                .is_some_and(|name| matches!(name, "repita" | "faca")) =>
        {
            text("m-1207c6f0250abbbc")
        }
        LearningTopic::Loop => hint.expression.as_deref().map_or_else(
            || text("m-889cb335e670803f"),
            |expression| {
                format!(
                    "{} `{expression}` {}.",
                    text("m-0b57be45c420f9c8"),
                    text("m-b40ae21496448a08")
                )
            },
        ),
        LearningTopic::Input => text("m-6b2975998fb064ae"),
        LearningTopic::Output if output_line_break(hint).is_some() => text("m-40ba72d0e40fcac8"),
        LearningTopic::Output => String::new(),
        LearningTopic::Program => String::new(),
        LearningTopic::Unrecognized => String::new(),
    }
}
