use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    let errors = match potoo_glossa_interpreter::parse(source) {
        Ok(program) => {
            return potoo_glossa_interpreter::check(&program)
                .err()
                .map(|error| {
                    SourceDiagnostic::at_line(
                        SourceDiagnosticKind::StaticAnalysis,
                        error.message,
                        error.span.line,
                        error.span.column,
                    )
                })
                .into_iter()
                .collect();
        }
        Err(errors) => errors,
    };
    errors
        .into_iter()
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
    let text = if message == "expected an expression" {
        "Informe um valor ou uma expressão nesta posição."
    } else if message == "expected an identifier"
        || message.contains("is a reserved word and cannot be an identifier")
    {
        "Confira se o identificador começa com uma letra e não é uma palavra reservada."
    } else if message == "a symbolic constant must have a literal value" {
        "Use um valor literal para declarar a constante."
    } else if message == "array extents must be positive integer literals or constants"
        || message == "array extents must be positive"
    {
        "Use dimensões inteiras positivas ou constantes inteiras positivas."
    } else if message == "expected a declared data type or ΑΡΧΗ" {
        "Declare um dos tipos ΑΚΕΡΑΙΕΣ, ΠΡΑΓΜΑΤΙΚΕΣ, ΧΑΡΑΚΤΗΡΕΣ ou ΛΟΓΙΚΕΣ."
    } else if message == "expected a function result type" {
        "Informe o tipo de retorno após os dois-pontos na assinatura da função."
    } else if message.starts_with("parameter ")
        && message.ends_with("must be declared in ΜΕΤΑΒΛΗΤΕΣ")
    {
        "Declare cada parâmetro na seção ΜΕΤΑΒΛΗΤΕΣ do subprograma."
    } else if message.starts_with("duplicate ")
        || message.contains("subprogram parameter names must be unique")
        || message.contains("is already declared")
    {
        "Use nomes distintos para constantes, variáveis e parâmetros no mesmo escopo."
    } else if message.starts_with("unknown variable") || message.starts_with("unknown array") {
        "Declare a variável no escopo em que é usada e confira a grafia."
    } else if message.contains("is uninitialized") || message.contains("did not assign its result")
    {
        "Atribua um valor antes de ler a variável ou o resultado da função."
    } else if message.contains("array index") || message.contains("cannot be indexed") {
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

pub(crate) fn suggestion_key(text: &str) -> Option<&'static str> {
    const KEYS: &[&str] = &[
        "Informe um valor ou uma expressão nesta posição.",
        "Declare a variável no escopo em que é usada e confira a grafia.",
        "Atribua um valor antes de ler a variável ou o resultado da função.",
        "Confira as dimensões e use índices entre 1 e o limite declarado.",
        "Confira o divisor e evite zero na divisão ou no resto.",
        "Confira a quantidade, os tipos e as dimensões dos argumentos declarados.",
        "Confira se os tipos dos valores são compatíveis com a operação.",
        "Feche o texto com uma aspa simples.",
        "Confira a estrutura da instrução e o elemento esperado nesta posição.",
        "Use um passo diferente de zero no laço.",
        "Confira o nome e a declaração do subprograma.",
        "Confira se o identificador começa com uma letra e não é uma palavra reservada.",
        "Use um valor literal para declarar a constante.",
        "Declare o tipo e as dimensões antes de usar o vetor ou a matriz.",
        "Use dimensões inteiras positivas ou constantes inteiras positivas.",
        "Declare um dos tipos ΑΚΕΡΑΙΕΣ, ΠΡΑΓΜΑΤΙΚΕΣ, ΧΑΡΑΚΤΗΡΕΣ ou ΛΟΓΙΚΕΣ.",
        "Informe o tipo de retorno após os dois-pontos na assinatura da função.",
        "Declare cada parâmetro na seção ΜΕΤΑΒΛΗΤΕΣ do subprograma.",
        "Use nomes distintos para constantes, variáveis e parâmetros no mesmo escopo.",
    ];
    KEYS.iter().copied().find(|key| *key == text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_diagnostics_match_the_interpreter_check() {
        for statement in ["ΓΡΑΨΕ missing", "x <- 'text'", "ΚΑΛΕΣΕ Missing()"] {
            let source = format!(
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\n{statement}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
            );
            let program = potoo_glossa_interpreter::parse(&source).unwrap();
            let native = potoo_glossa_interpreter::check(&program).unwrap_err();
            let diagnostics = analyze(&source);
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].kind, SourceDiagnosticKind::StaticAnalysis);
            assert_eq!(diagnostics[0].message, native.message);
            assert_eq!(
                (diagnostics[0].line, diagnostics[0].column),
                (native.span.line, native.span.column)
            );
        }
    }

    #[test]
    fn invalid_source_parse_measurement() {
        if std::env::var_os("POTOO_MEASURE_GLOSSA_ERRORS").is_none() {
            return;
        }
        use std::hint::black_box;
        use std::time::Instant;

        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\n{}ΓΡΑΨΕ (\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            "ΓΡΑΨΕ 1\n".repeat(2_000)
        );
        assert!(potoo_glossa_interpreter::parse(&source).is_err());
        let mut previous = Vec::new();
        let mut current = Vec::new();
        for _ in 0..7 {
            let start = Instant::now();
            if black_box(potoo_glossa_interpreter::parse(black_box(&source))).is_err() {
                let _ = black_box(potoo_glossa_interpreter::parse(black_box(&source)));
            }
            previous.push(start.elapsed().as_micros());
            let start = Instant::now();
            let diagnostics = analyze(black_box(&source));
            assert!(!black_box(diagnostics).is_empty());
            current.push(start.elapsed().as_micros());
        }
        previous.sort_unstable();
        current.sort_unstable();
        eprintln!(
            "GLOSSA_INVALID|previous_us={}|current_us={}",
            previous[3], current[3]
        );
    }

    #[test]
    fn parser_errors_receive_distinct_pedagogical_suggestions() {
        let cases = [
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ (\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Informe um valor ou uma expressão nesta posição.",
            ),
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΛΑΘΟΣ: x\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Declare um dos tipos ΑΚΕΡΑΙΕΣ, ΠΡΑΓΜΑΤΙΚΕΣ, ΧΑΡΑΚΤΗΡΕΣ ou ΛΟΓΙΚΕΣ.",
            ),
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[0]\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Use dimensões inteiras positivas ou constantes inteiras positivas.",
            ),
        ];
        for (source, expected) in cases {
            let errors = analyze(source);
            assert_eq!(
                suggestion(&errors[0].message),
                Some(expected),
                "{source}: {:?}",
                errors[0].message
            );
            assert!(suggestion_key(expected).is_some());
        }
    }

    #[test]
    fn preserves_parser_spans_and_does_not_predict_runtime_errors() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ άγνωστο\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        assert_eq!(
            analyze(source)[0].kind,
            SourceDiagnosticKind::StaticAnalysis
        );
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
