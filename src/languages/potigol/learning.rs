use crate::features::source::{RecoveryStatus, SourceIndex, recover_parse};
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind, SourceLineAnalysisOutcome};
use potoo_potigol_interpreter::{Diagnostic, DiagnosticKind, parse};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;

#[cfg(test)]
use crate::languages::model::{SourceConstruct, SourceLineAnalysis};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    if one_based_line == 0 {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }
    let line_count = SourceIndex::new(source).line_count();
    if one_based_line > line_count {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }

    PreparedProgram::with_line_count(source, line_count, is_cancelled)
        .analyze(source, one_based_line)
}

/// Reuses the interpreter's recovered program while the cursor moves in one revision.
pub(crate) struct PreparedProgram {
    recovered: crate::features::source::RecoveryOutcome<
        Arc<potoo_potigol_interpreter::ast::Program>,
        SourceDiagnostic,
    >,
    line_count: usize,
    lines: RefCell<VecDeque<(usize, SourceLineAnalysisOutcome)>>,
}

const CACHED_LINES: usize = 8;

pub(super) fn editor_expression(
    source: &str,
    line: usize,
    column: usize,
) -> Option<crate::languages::editor::EditorExpression> {
    super::analysis_cache::expression(source, line, column, || {
        (crate::languages::editor::native_expression!(potoo_potigol_interpreter))(
            source, line, column,
        )
    })
}

pub(super) fn constant_conditions(
    source: &str,
) -> Vec<crate::languages::editor::EditorConstantCondition> {
    super::analysis_cache::conditions(source, || {
        (crate::languages::editor::native_constant_conditions!(potoo_potigol_interpreter))(source)
    })
}

impl PreparedProgram {
    pub(crate) fn new(source: &str, is_cancelled: &dyn Fn() -> bool) -> Self {
        Self::with_line_count(source, SourceIndex::new(source).line_count(), is_cancelled)
    }

    fn with_line_count(source: &str, line_count: usize, is_cancelled: &dyn Fn() -> bool) -> Self {
        let mut original = true;
        let recovered = recover_parse(
            source,
            |candidate| {
                if std::mem::take(&mut original) {
                    super::analysis_cache::parse(candidate)
                } else {
                    parse(candidate).map(Arc::new)
                }
            },
            |diagnostic: &Diagnostic| (diagnostic.span.start.line, diagnostic.span.start.column),
            crate::languages::potigol::syntax_analysis::views::mask_diagnostic_statement,
            is_cancelled,
        );
        Self {
            line_count,
            recovered: crate::features::source::RecoveryOutcome {
                program: recovered.program,
                diagnostics: if recovered.status == RecoveryStatus::Cancelled {
                    Vec::new()
                } else {
                    recovered
                        .diagnostics
                        .into_iter()
                        .map(|diagnostic| to_source_diagnostic(source, diagnostic))
                        .collect()
                },
                status: recovered.status,
            },
            lines: RefCell::default(),
        }
    }

    pub(crate) fn analyze(&self, source: &str, one_based_line: usize) -> SourceLineAnalysisOutcome {
        // A prepared program and its cached lines belong to the same source revision.
        let mut lines = self.lines.borrow_mut();
        if let Some(index) = lines.iter().position(|(line, _)| *line == one_based_line) {
            let entry = lines.remove(index).expect("cached line exists");
            let outcome = entry.1.clone();
            lines.push_front(entry);
            return outcome;
        }
        drop(lines);
        let outcome = self.analyze_uncached(source, one_based_line);
        if !matches!(outcome, SourceLineAnalysisOutcome::Cancelled) {
            let mut lines = self.lines.borrow_mut();
            if lines.len() == CACHED_LINES {
                lines.pop_back();
            }
            lines.push_front((one_based_line, outcome.clone()));
        }
        outcome
    }

    fn analyze_uncached(&self, source: &str, one_based_line: usize) -> SourceLineAnalysisOutcome {
        if self.recovered.status == RecoveryStatus::Cancelled {
            return SourceLineAnalysisOutcome::Cancelled;
        }
        if one_based_line == 0 || one_based_line > self.line_count {
            return SourceLineAnalysisOutcome::Complete {
                analysis: None,
                diagnostics: Vec::new(),
            };
        }
        let mut diagnostics = self.recovered.diagnostics.clone();

        match self.recovered.status {
            RecoveryStatus::Cancelled => SourceLineAnalysisOutcome::Cancelled,
            RecoveryStatus::Stalled | RecoveryStatus::LimitReached => {
                SourceLineAnalysisOutcome::Incomplete { diagnostics }
            }
            RecoveryStatus::Complete => {
                let Some(program) = self.recovered.program.as_ref() else {
                    return SourceLineAnalysisOutcome::Incomplete { diagnostics };
                };
                let native = if diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.line == one_based_line)
                {
                    None
                } else {
                    potoo_potigol_interpreter::editor_line(program, source, one_based_line)
                };
                if native.as_ref().is_some_and(|line| {
                    potoo_potigol_interpreter::editor_missing_jerimum_import(program, line)
                }) {
                    if let Some(line) = native.as_ref() {
                        diagnostics.push(SourceDiagnostic::at_line(
                        SourceDiagnosticKind::StaticAnalysis,
                        "A chamada pertence à biblioteca Jerimum, mas ela não foi importada. Adicione `use \"jerimum\"` no início do arquivo.".to_owned(),
                        line.line,
                        line.column,
                    ));
                    }
                }
                let analysis = native.map(|line| {
                    crate::languages::editor::map_editor_line!(potoo_potigol_interpreter, line)
                });
                SourceLineAnalysisOutcome::Complete {
                    analysis,
                    diagnostics,
                }
            }
        }
    }
}

fn to_source_diagnostic(source: &str, diagnostic: Diagnostic) -> SourceDiagnostic {
    let kind = match diagnostic.kind {
        DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
        DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
        DiagnosticKind::Type => SourceDiagnosticKind::Type,
        DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
    };
    let (line, column) = crate::languages::potigol::diagnostics::missing_output_argument_location(
        source,
        kind,
        &diagnostic.message,
        diagnostic.span.start.line,
        diagnostic.span.start.column,
    )
    .unwrap_or((diagnostic.span.start.line, diagnostic.span.start.column));
    SourceDiagnostic::at_line(kind, diagnostic.message, line, column)
}

#[cfg(test)]
mod prepared_tests {
    use super::*;

    #[test]
    fn prepared_analysis_preserves_recovered_lines_and_diagnostics() {
        let source = "valor = 3\n@\nescreva valor";
        let prepared = PreparedProgram::new(source, &|| false);
        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(output),
            diagnostics,
        } = prepared.analyze(source, 3)
        else {
            panic!("the output after the invalid token should be recoverable");
        };
        assert_eq!(output.construct, SourceConstruct::Output);
        assert_eq!(output.line, 3);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].kind, SourceDiagnosticKind::Lexical);
        assert_eq!(diagnostics[0].line, 2);
        let SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: on_error,
        } = prepared.analyze(source, 2)
        else {
            panic!("the invalid line should only expose its diagnostic");
        };
        assert_eq!(on_error, diagnostics);
    }

    #[test]
    fn prepared_analysis_uses_native_input_and_jerimum_facts() {
        let source =
            "use \"jerimum\"\nx = leia_inteiro\njogo.distancia(1, 2, 3, 4)\nobj.leia_inteiro()";
        let prepared = PreparedProgram::new(source, &|| false);
        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(input),
            diagnostics,
        } = prepared.analyze(source, 2)
        else {
            panic!("the input binding should be recognized");
        };
        assert!(diagnostics.is_empty());
        assert_eq!(input.construct, SourceConstruct::Input);
        assert_eq!(input.call.as_ref().unwrap().member, "leia_inteiro");

        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(call),
            diagnostics,
        } = prepared.analyze(source, 3)
        else {
            panic!("the Jerimum call should be recognized");
        };
        assert!(diagnostics.is_empty());
        let call = call.call.unwrap();
        assert_eq!(call.member, "distancia");
        assert_eq!(call.library.as_deref(), Some("jerimum"));

        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(call),
            diagnostics,
        } = prepared.analyze(source, 4)
        else {
            panic!("the method should be recognized");
        };
        assert!(diagnostics.is_empty());
        assert_eq!(call.construct, SourceConstruct::MethodCall);
    }

    #[test]
    fn prepared_analysis_reports_missing_jerimum_import() {
        let source = "Desenho.desenhe(g)";
        let prepared = PreparedProgram::new(source, &|| false);
        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(call),
            diagnostics,
        } = prepared.analyze(source, 1)
        else {
            panic!("the method should be recognized without the import");
        };
        assert_eq!(call.construct, SourceConstruct::MethodCall);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].kind, SourceDiagnosticKind::StaticAnalysis);
        assert_eq!((diagnostics[0].line, diagnostics[0].column), (1, 1));
        assert!(diagnostics[0].message.contains("use \"jerimum\""));
    }

    #[test]
    fn cancelled_preparation_does_not_return_an_analysis() {
        let source = "escreva 1";
        let prepared = PreparedProgram::new(source, &|| true);
        for line in 0..=2 {
            assert_eq!(
                prepared.analyze(source, line),
                SourceLineAnalysisOutcome::Cancelled
            );
        }
    }

    #[test]
    fn revisited_lines_reuse_bounded_prepared_results() {
        let source = "escreva 1\nescreva 2\nescreva 3\nescreva 4\nescreva 5\nescreva 6\nescreva 7\nescreva 8\nescreva 9";
        let prepared = PreparedProgram::new(source, &|| false);
        for line in 1..=9 {
            assert_eq!(
                prepared.analyze(source, line),
                prepared.analyze_uncached(source, line)
            );
        }
        assert_eq!(prepared.lines.borrow().len(), CACHED_LINES);
        assert!(!prepared.lines.borrow().iter().any(|(line, _)| *line == 1));
        let _ = prepared.analyze(source, 3);
        assert_eq!(
            prepared.lines.borrow().front().map(|entry| entry.0),
            Some(3)
        );
    }
}

#[cfg(test)]
#[path = "../../../tests/learning/potigol_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "learning_tests.rs"]
mod structure_tests;
