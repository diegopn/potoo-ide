use crate::features::source::{RecoveryStatus, SourceIndex, recover_parse};
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind, SourceLineAnalysisOutcome};
use potoo_gportugol_interpreter::{Diagnostic, DiagnosticKind};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let source_index = SourceIndex::new_ignoring_leading_bom(source);
    if one_based_line == 0 || one_based_line > source_index.line_count() {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }

    let recovered = recover_parse(
        source,
        potoo_gportugol_interpreter::parse_for_editor,
        |diagnostic: &Diagnostic| (diagnostic.span.start.line, diagnostic.span.start.column),
        crate::languages::portugol::g_portugol::syntax_analysis::views::mask_diagnostic_statement,
        is_cancelled,
    );
    let mut diagnostics = recovered
        .diagnostics
        .into_iter()
        .map(to_source_diagnostic)
        .collect::<Vec<_>>();
    if !is_cancelled()
        && let Some(warning) =
            crate::languages::portugol::g_portugol::diagnostics::unclosed_block_comment_diagnostic(
                source,
            )
    {
        diagnostics.push(warning);
    }

    match recovered.status {
        RecoveryStatus::Cancelled => SourceLineAnalysisOutcome::Cancelled,
        RecoveryStatus::Stalled | RecoveryStatus::LimitReached => {
            SourceLineAnalysisOutcome::Incomplete { diagnostics }
        }
        RecoveryStatus::Complete => {
            let Some(program) = recovered.program else {
                return SourceLineAnalysisOutcome::Incomplete { diagnostics };
            };
            let analysis = if diagnostics
                .iter()
                .any(|diagnostic| diagnostic.line == one_based_line)
            {
                None
            } else {
                potoo_gportugol_interpreter::editor_line(&program, source, one_based_line).map(
                    |line| {
                        crate::languages::editor::map_editor_line!(
                            potoo_gportugol_interpreter,
                            line
                        )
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
    SourceDiagnostic {
        kind,
        message: diagnostic.message,
        line: diagnostic.span.start.line,
        column: diagnostic.span.start.column,
        byte_range: Some(diagnostic.span.start.byte_offset..diagnostic.span.end.byte_offset),
    }
}

#[path = "../../../../tests/learning/gportugol_tests.rs"]
#[cfg(test)]
mod tests;
