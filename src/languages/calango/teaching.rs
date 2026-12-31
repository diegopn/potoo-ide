use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    if hint.topic != crate::features::learning::LearningTopic::Output {
        return None;
    }
    potoo_calango_interpreter::editor_output_line_break(hint.name.as_deref()?)
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: potoo_calango_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::Default,
    output_line_break,
    ..TeachingRules::DEFAULT
};

#[cfg(test)]
mod tests {
    use crate::features::learning::{LearningTopic, learning_hint};
    use crate::languages::model::Language;

    #[test]
    fn calango_return_explains_the_actual_returned_expression() {
        let source = "algoritmo aula;\nfuncao inteiro dobro(inteiro valor)\nretorna valor * 2;\nfimFuncao\nprincipal\nescreval(dobro(3));\nfimPrincipal";
        let hint = learning_hint(source, 3, Language::Calango);
        assert_eq!(hint.topic, LearningTopic::Return);
        assert_eq!(hint.expression.as_deref(), Some("valor * 2"));
    }
}
