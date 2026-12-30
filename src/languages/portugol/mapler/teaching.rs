use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    if hint.topic != crate::features::learning::LearningTopic::Output {
        return None;
    }
    potoo_mapler_interpreter::editor_output_line_break(hint.name.as_deref()?)
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: potoo_mapler_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::Default,
    output_line_break,
    module_calls: true,
    ..TeachingRules::DEFAULT
};

#[cfg(test)]
mod tests {
    use crate::features::learning::{LearningTopic, learning_hint};
    use crate::languages::model::Language;

    #[test]
    fn mapler_teaches_output_conditions_and_repeat() {
        let source = r#"variaveis
  i: inteiro;
inicio
  escrever "Olá", i;
  se i = 0 entao
    repita
      i <- i + 1;
    ate i < 3;
  fim se;
fim.
"#;
        let output = learning_hint(source, 4, Language::Mapler);
        assert_eq!(output.topic, LearningTopic::Output);
        assert_eq!(output.expression.as_deref(), Some("\"Olá\", i"));
        let condition = learning_hint(source, 5, Language::Mapler);
        assert_eq!(condition.topic, LearningTopic::Decision);
        assert_eq!(condition.expression.as_deref(), Some("i = 0"));
        assert_eq!(
            learning_hint(source, 6, Language::Mapler).topic,
            LearningTopic::Loop
        );
    }
}
