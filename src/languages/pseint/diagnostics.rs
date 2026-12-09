use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    potoo_pseint_interpreter::check(source)
        .err()
        .into_iter()
        .map(|diagnostic| {
            SourceDiagnostic::at_line(
                SourceDiagnosticKind::Syntax,
                diagnostic.message,
                diagnostic.line,
                diagnostic.column,
            )
        })
        .collect()
}
