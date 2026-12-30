use crate::features::source::{RecoveryStatus, recover_parse};
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind, SourceLineAnalysisOutcome};

use potoo_portugol_interpreter::{Diagnostic, DiagnosticKind, ast::Program, parse};

/// Parses source with the interpreter AST and describes the construct at `one_based_line`.
pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    if one_based_line == 0 || one_based_line > source.lines().count() {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }

    let recovered = PreparedProgram::new(source, is_cancelled);
    recovered.analyze(source, one_based_line)
}

/// One recovered program can serve several selected lines of the same revision.
pub(crate) struct PreparedProgram {
    recovered: crate::features::source::RecoveryOutcome<Program, Diagnostic>,
}

impl PreparedProgram {
    pub(crate) fn new(source: &str, is_cancelled: &dyn Fn() -> bool) -> Self {
        let recovered = recover_parse(
            source,
            parse,
            |diagnostic: &Diagnostic| (diagnostic.line, diagnostic.column),
            crate::languages::portugol::studio_20::syntax_analysis::views::mask_diagnostic_statement,
            is_cancelled,
        );
        Self { recovered }
    }

    pub(crate) fn analyze(&self, source: &str, one_based_line: usize) -> SourceLineAnalysisOutcome {
        let recovered = &self.recovered;
        if one_based_line == 0 || one_based_line > source.lines().count() {
            return SourceLineAnalysisOutcome::Complete {
                analysis: None,
                diagnostics: Vec::new(),
            };
        }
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
                    potoo_portugol_interpreter::editor_line(program, source, one_based_line).map(
                        |line| {
                            crate::languages::editor::map_editor_line!(
                                potoo_portugol_interpreter,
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
mod prepared_tests {
    use super::*;

    #[test]
    fn prepared_program_matches_fresh_analysis_for_each_line() {
        for source in [
            "programa {\n funcao inicio() {\n inteiro x = 1\n escreva(x)\n }\n}",
            "programa {\n funcao inicio() {\n inteiro x =\n escreva(2)\n }\n}",
        ] {
            let prepared = PreparedProgram::new(source, &|| false);
            for line in 1..=source.lines().count() + 1 {
                assert_eq!(
                    prepared.analyze(source, line),
                    profile_adapter(source, line, &|| false)
                );
            }
        }
    }
}
