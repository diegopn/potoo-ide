use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

// The public diagnostic has no category. Only classify messages whose
// origin is explicit in the interpreter's type checker.
pub(super) fn is_type_error(message: &str) -> bool {
    matches!(
        message,
        "No coinciden los tipos." | "El subíndice debe ser numérico."
    )
}

pub(super) fn message_with_backtrace(diagnostic: &potoo_pseint_interpreter::Diagnostic) -> String {
    let mut message = diagnostic.message.clone();
    for frame in &diagnostic.backtrace {
        message.push_str(&format!(
            "\n...dentro del subproceso {}, invocado desde la línea {}.",
            frame.routine, frame.line
        ));
    }
    message
}

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    potoo_pseint_interpreter::check(source)
        .err()
        .into_iter()
        .map(|diagnostic| {
            SourceDiagnostic::at_line(
                if is_type_error(&diagnostic.message) {
                    SourceDiagnosticKind::Type
                } else {
                    SourceDiagnosticKind::Syntax
                },
                diagnostic.message,
                diagnostic.line,
                diagnostic.column,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_positions_and_distinguishes_confirmed_type_errors() {
        let source = "Algoritmo Prueba\n// español\nEscribir \"á // texto\"\nx <- 1 + Verdadero\nFinAlgoritmo";
        let original = potoo_pseint_interpreter::check(source).unwrap_err();
        let diagnostics = analyze(source);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].kind, SourceDiagnosticKind::Type);
        assert_eq!(
            (diagnostics[0].line, diagnostics[0].column),
            (original.line, original.column)
        );
        assert_eq!(diagnostics[0].message, original.message);
        assert_eq!(diagnostics[0].line, 4);

        let malformed = "Algoritmo Prueba\n// comentario\nSi Verdadero Entonces\nFinAlgoritmo";
        let diagnostic = &analyze(malformed)[0];
        assert_eq!(diagnostic.kind, SourceDiagnosticKind::Syntax);
        assert_eq!(diagnostic.line, 4);
        assert!(diagnostic.column > 0);
        assert!(
            analyze("Algoritmo Prueba\n// Leer x\nEscribir 'si <- 2'\nFinAlgoritmo").is_empty()
        );
    }

    #[test]
    fn runtime_backtrace_keeps_routine_names_and_original_message() {
        let source = "SubProceso Fallar()\nEscribir 1 / 0\nFinSubProceso\nAlgoritmo Demo\nFallar()\nFinAlgoritmo";
        let error =
            potoo_pseint_interpreter::run(source, &mut std::io::Cursor::new([]), &mut Vec::new())
                .unwrap_err();
        let message = message_with_backtrace(&error);
        assert!(message.starts_with(&error.message));
        assert!(!error.backtrace.is_empty());
        for frame in &error.backtrace {
            assert!(message.contains(&frame.routine));
        }
    }
}
