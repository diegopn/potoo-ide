use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    potoo_glossa_interpreter::parse(source)
        .err()
        .into_iter()
        .flatten()
        .map(|diagnostic| {
            SourceDiagnostic::at_line(
                if diagnostic.message.starts_with("unexpected character")
                    || diagnostic.message == "unterminated character literal"
                {
                    SourceDiagnosticKind::Lexical
                } else {
                    SourceDiagnosticKind::Syntax
                },
                diagnostic.message,
                diagnostic.span.line,
                diagnostic.span.column,
            )
        })
        .collect()
}

pub(crate) fn suggestion(message: &str) -> Option<&'static str> {
    let text = if message.starts_with("unknown variable") || message.starts_with("unknown array") {
        "Declare a variável no escopo em que é usada e confira a grafia."
    } else if message.contains("is uninitialized") || message.contains("did not assign its result")
    {
        "Atribua um valor antes de ler a variável ou o resultado da função."
    } else if message.contains("array index")
        || message.contains("array indexes")
        || message.contains("array index(es)")
        || message.contains("cannot be indexed")
    {
        "Confira as dimensões e use índices entre 1 e o limite declarado."
    } else if message == "division by zero"
        || message == "invalid integer division"
        || message == "invalid integer remainder"
    {
        "Confira o divisor e evite zero na divisão ou no resto."
    } else if message.contains("argument")
        || message.contains("expects ")
        || message.starts_with("parameter ")
    {
        "Confira a quantidade, os tipos e as dimensões dos argumentos declarados."
    } else if message.contains("cannot be assigned")
        || message.contains("cannot be assigned to")
        || message.contains("type")
        || message.contains("numeric value required")
        || message.contains("requires logical")
    {
        "Confira se os tipos dos valores são compatíveis com a operação."
    } else if message == "unterminated character literal" {
        "Feche o texto com uma aspa simples."
    } else if message.starts_with("expected ") {
        "Confira a estrutura da instrução e o elemento esperado nesta posição."
    } else if message.contains("step cannot be zero") {
        "Use um passo diferente de zero no laço."
    } else if message.contains("unknown function") || message.contains("unknown procedure") {
        "Confira o nome e a declaração do subprograma."
    } else {
        return None;
    };
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_parser_spans_and_does_not_predict_runtime_errors() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ άγνωστο\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        assert!(analyze(source).is_empty());
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ @\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        let errors = analyze(source);
        assert_eq!((errors[0].line, errors[0].column), (3, 7));
    }

    #[test]
    fn advice_matches_runtime_messages() {
        for message in [
            "unknown variable X",
            "variable X is uninitialized",
            "array index 0 is outside 1..=3",
            "division by zero",
            "F expects 1 argument(s), received 2",
            "value of type real cannot be assigned to integer",
        ] {
            assert!(suggestion(message).is_some(), "{message}");
        }
        assert!(suggestion("unrecognized message").is_none());
    }
}
