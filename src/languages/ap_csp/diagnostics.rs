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
