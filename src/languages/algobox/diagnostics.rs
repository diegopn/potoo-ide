use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    potoo_algobox_interpreter::parse(source)
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|diagnostic| {
            SourceDiagnostic::at_line(
                SourceDiagnosticKind::Syntax,
                diagnostic.message,
                diagnostic.span.line,
                diagnostic.span.column,
            )
        })
        .collect()
}
