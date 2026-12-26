use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    let program = match potoo_ap_csp_pseudocode_interpreter::parse(source) {
        Ok(program) => program,
        Err(diagnostics) => return convert(diagnostics, SourceDiagnosticKind::Syntax),
    };
    potoo_ap_csp_pseudocode_interpreter::check(program)
        .err()
        .map(|diagnostics| convert(diagnostics, SourceDiagnosticKind::Type))
        .unwrap_or_default()
}

fn convert(
    diagnostics: Vec<potoo_ap_csp_pseudocode_interpreter::Diagnostic>,
    kind: SourceDiagnosticKind,
) -> Vec<SourceDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| {
            SourceDiagnostic::at_line(
                kind,
                diagnostic.message,
                diagnostic.span.line,
                diagnostic.span.column,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_and_robot_errors_keep_interpreter_messages_and_locations() {
        let source = "// comentário\n\nitems ← [1, 2]\n  APPEND(items)\n";
        let diagnostics = analyze(source);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].kind, SourceDiagnosticKind::Type);
        let checked = potoo_ap_csp_pseudocode_interpreter::check(
            potoo_ap_csp_pseudocode_interpreter::parse(source).unwrap(),
        )
        .err()
        .unwrap();
        assert_eq!(diagnostics[0].message, checked[0].message);
        // The checker currently returns a default span for invalid calls.
        assert_eq!(
            (diagnostics[0].line, diagnostics[0].column),
            (checked[0].span.line, checked[0].span.column)
        );
        let robot = analyze("  CAN_MOVE()\n");
        assert_eq!(robot[0].kind, SourceDiagnosticKind::Type);
        assert!(robot[0].message.contains("CAN_MOVE"));
        assert!(analyze("// unused commands\n\n").is_empty());
    }
}
