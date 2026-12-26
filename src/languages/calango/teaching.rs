use crate::features::learning::{DimensionStyle, LearningHint, TeachingRules};

fn output_line_break(hint: &LearningHint) -> Option<bool> {
    match hint.name.as_deref() {
        Some("escreval") => Some(true),
        Some("escreva") => Some(false),
        _ => None,
    }
}

pub(crate) static RULES: TeachingRules = TeachingRules {
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &["verdadeiro"],
        false_literals: &["falso"],
        declaration_prefixes: &[],
        condition_starts: &["se "],
        condition_ends: &[" então", " entao"],
        loop_starts: &["enquanto"],
        repeat_starts: &["repita"],
        repeat_ends: &["até", "ate"],
        loop_ends: &[" faça", " faca", " {"],
        return_starts: &["retorna"],
    },
    assignment_operator: "=",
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
