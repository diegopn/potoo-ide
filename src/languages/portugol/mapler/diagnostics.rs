use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    let errors = match potoo_mapler_interpreter::parse(source) {
        Ok(program) => potoo_mapler_interpreter::check(&program)
            .err()
            .unwrap_or_default(),
        Err(errors) => errors,
    };
    errors
        .into_iter()
        .map(|diagnostic| SourceDiagnostic {
            kind: match diagnostic.kind {
                potoo_mapler_interpreter::DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
                potoo_mapler_interpreter::DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
                potoo_mapler_interpreter::DiagnosticKind::Type => SourceDiagnosticKind::Type,
                potoo_mapler_interpreter::DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
            },
            message: diagnostic.message,
            line: diagnostic.line,
            column: diagnostic.column,
            byte_range: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::analyze;
    use crate::languages::model::SourceDiagnosticKind;

    #[test]
    fn mapler_checks_documented_expressions_and_types() {
        let source = r#"variaveis
  a: inteiro;
  ok: logico;
inicio
  a <- 2 + 3 * 4;
  ok <- nao (a < 2) e a >= 3 ou falso;
fim.
"#;
        assert!(analyze(source).is_empty());
        let invalid = source.replace("a <- 2 + 3 * 4;", "a <- 2.5;");
        let diagnostics = analyze(&invalid);
        assert!(diagnostics.iter().any(
            |diagnostic| diagnostic.kind == SourceDiagnosticKind::Type && diagnostic.line == 5
        ));
    }
}
