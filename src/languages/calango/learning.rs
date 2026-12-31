use crate::features::source::{RecoveryStatus, SourceIndex};
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind, SourceLineAnalysisOutcome};

use potoo_calango_interpreter::{Diagnostic, DiagnosticKind};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let source_index = SourceIndex::new_lf_only(source);
    if one_based_line == 0 || one_based_line > source_index.line_count() {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }

    let Some(recovered) = super::analysis_cache::recover(source, is_cancelled) else {
        return SourceLineAnalysisOutcome::Cancelled;
    };
    let diagnostics = recovered
        .diagnostics
        .iter()
        .cloned()
        .map(to_source_diagnostic)
        .collect::<Vec<_>>();

    match recovered.status {
        RecoveryStatus::Cancelled => SourceLineAnalysisOutcome::Cancelled,
        RecoveryStatus::Stalled | RecoveryStatus::LimitReached => {
            SourceLineAnalysisOutcome::Incomplete { diagnostics }
        }
        RecoveryStatus::Complete => {
            let Some(program) = recovered.program.as_ref() else {
                return SourceLineAnalysisOutcome::Incomplete { diagnostics };
            };
            let analysis = if diagnostics
                .iter()
                .any(|diagnostic| diagnostic.line == one_based_line)
            {
                None
            } else {
                potoo_calango_interpreter::editor_line(program, source, one_based_line).map(
                    |line| {
                        crate::languages::editor::map_editor_line!(potoo_calango_interpreter, line)
                    },
                )
            };
            SourceLineAnalysisOutcome::Complete {
                analysis,
                diagnostics,
            }
        }
    }
}

fn to_source_diagnostic(diagnostic: Diagnostic) -> SourceDiagnostic {
    let kind = match diagnostic.kind {
        DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
        DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
        DiagnosticKind::Type => SourceDiagnosticKind::Type,
        DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
    };
    SourceDiagnostic::at_line(kind, diagnostic.message, diagnostic.line, diagnostic.column)
}

#[cfg(test)]
#[path = "../../../tests/learning/calango_tests.rs"]
mod tests;
