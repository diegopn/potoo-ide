use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    potoo_visualg_interpreter::parse(source)
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|diagnostic| SourceDiagnostic {
            kind: match diagnostic.kind {
                potoo_visualg_interpreter::DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
                potoo_visualg_interpreter::DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
                potoo_visualg_interpreter::DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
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
    fn visualg_rejects_nested_routine_declarations() {
        let source = r#"algoritmo "aninhamento"
procedimento externo()
procedimento interno()
inicio
fimprocedimento
inicio
fimprocedimento
inicio
externo()
fimalgoritmo
"#;
        let diagnostics = analyze(source);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].kind, SourceDiagnosticKind::Syntax);
        assert_eq!(diagnostics[0].line, 3);
    }

    #[test]
    fn visualg_accepts_calls_between_top_level_routines() {
        let source = r#"algoritmo "chamadas"
procedimento interno()
inicio
  escreva("ok")
fimprocedimento
procedimento externo()
inicio
  interno()
fimprocedimento
inicio
  externo()
fimalgoritmo
"#;
        assert!(analyze(source).is_empty());
    }
}
