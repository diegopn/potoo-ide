use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    potoo_calango_interpreter::parse(source)
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|diagnostic| SourceDiagnostic {
            kind: match diagnostic.kind {
                potoo_calango_interpreter::DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
                potoo_calango_interpreter::DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
                potoo_calango_interpreter::DiagnosticKind::Type => SourceDiagnosticKind::Type,
                potoo_calango_interpreter::DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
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
    use super::*;

    #[test]
    fn calango_diagnostics_preserve_category_message_and_unicode_location() {
        for source in [
            "algoritmo aula;\nprincipal\n// ação\n\nescreval(\"olá\"); @;\nfimPrincipal",
            "algoritmo aula;\nprincipal\nescreva(1, , 2);\nfimPrincipal",
        ] {
            let expected = potoo_calango_interpreter::parse(source).unwrap_err();
            let actual = analyze(source);
            assert_eq!(actual.len(), expected.len());
            for (actual, expected) in actual.iter().zip(expected) {
                let kind = match expected.kind {
                    potoo_calango_interpreter::DiagnosticKind::Lexical => {
                        SourceDiagnosticKind::Lexical
                    }
                    potoo_calango_interpreter::DiagnosticKind::Syntax => {
                        SourceDiagnosticKind::Syntax
                    }
                    potoo_calango_interpreter::DiagnosticKind::Type => SourceDiagnosticKind::Type,
                    potoo_calango_interpreter::DiagnosticKind::Runtime => {
                        SourceDiagnosticKind::Runtime
                    }
                };
                assert_eq!(actual.kind, kind);
                assert_eq!(actual.message, expected.message);
                assert_eq!(
                    (actual.line, actual.column),
                    (expected.line, expected.column)
                );
            }
        }
        assert!(analyze("algoritmo aula;\nprincipal\nfimPrincipal").is_empty());
    }
}
