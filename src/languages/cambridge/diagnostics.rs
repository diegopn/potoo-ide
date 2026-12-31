use potoo_cambridge_pseudocode_interpreter as cambridge;

use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    let program = match cambridge::parse(source, super::EDITION) {
        Ok(program) => program,
        Err(diagnostics) => return convert(diagnostics, SourceDiagnosticKind::Syntax),
    };
    cambridge::check(&program)
        .err()
        .map(|diagnostics| convert(diagnostics, SourceDiagnosticKind::Type))
        .unwrap_or_default()
}

fn convert(
    diagnostics: Vec<cambridge::Diagnostic>,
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
    fn reports_invalid_programs() {
        assert!(!analyze("FUNCTION Missing() RETURNS INTEGER\nOUTPUT 1\nENDFUNCTION\n").is_empty());
        assert!(!analyze("IF TRUE THEN\nOUTPUT 1\n").is_empty());
    }
}
