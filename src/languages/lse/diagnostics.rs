use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    potoo_lse_interpreter::parse(source)
        .err()
        .into_iter()
        .flatten()
        .map(|diagnostic| {
            SourceDiagnostic::at_line(
                SourceDiagnosticKind::Syntax,
                diagnostic.message,
                diagnostic.span.line.max(1),
                diagnostic.span.column.max(1),
            )
        })
        .collect()
}
