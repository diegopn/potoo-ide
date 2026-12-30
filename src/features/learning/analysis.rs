use super::diagnostics;
use super::*;

#[cfg(test)]
pub(crate) fn learning_hint(
    source: &str,
    one_based_line: usize,
    language: Language,
) -> LearningHint {
    learning_hint_with_runtime(source, one_based_line, language, &[])
}

#[cfg(test)]
pub(crate) fn learning_hint_with_runtime(
    source: &str,
    one_based_line: usize,
    language: Language,
    runtime_diagnostics: &[ExecutionDiagnostic],
) -> LearningHint {
    learning_hint_with_runtime_cancellable(
        source,
        one_based_line,
        language,
        runtime_diagnostics,
        || false,
    )
    .expect("an uncancellable analysis always returns a hint")
}

#[cfg(test)]
pub(crate) fn learning_hint_with_runtime_cancellable<F>(
    source: &str,
    one_based_line: usize,
    language: Language,
    runtime_diagnostics: &[ExecutionDiagnostic],
    is_cancelled: F,
) -> Option<LearningHint>
where
    F: Fn() -> bool,
{
    learning_hint_with_adapter(
        source,
        one_based_line,
        language,
        runtime_diagnostics,
        is_cancelled,
        None,
    )
}

pub(crate) fn learning_hint_with_adapter<F>(
    source: &str,
    one_based_line: usize,
    language: Language,
    runtime_diagnostics: &[ExecutionDiagnostic],
    is_cancelled: F,
    prepared_adapter: Option<
        &mut dyn FnMut(&str, usize, &dyn Fn() -> bool) -> SourceLineAnalysisOutcome,
    >,
) -> Option<LearningHint>
where
    F: Fn() -> bool,
{
    if is_cancelled() {
        return None;
    }
    let profile = language.profile();
    let code_line = (profile.source_line_code)(source, one_based_line);
    if is_cancelled() {
        return None;
    }
    let blank =
        code_line.trim().is_empty() && (profile.is_blank_or_line_comment)(source, one_based_line);
    if is_cancelled() {
        return None;
    }
    if blank {
        return Some(LearningHint {
            line: one_based_line.max(1),
            column: 1,
            language,
            topic: LearningTopic::Unrecognized,
            output_line_break: None,
            name: None,
            return_type: None,
            target: None,
            parameters: Vec::new(),
            variables: Vec::new(),
            expression: None,
            experiment_expression: None,
            call: None,
            problems: Vec::new(),
        });
    }
    let line = code_line.trim();
    let (facts, column, mut problems) = match language.profile().learning {
        Some(adapter) => {
            let outcome = match prepared_adapter {
                Some(prepared) => prepared(source, one_based_line, &is_cancelled),
                None => adapter(source, one_based_line, &is_cancelled),
            };
            if is_cancelled() {
                return None;
            }
            let mapped = recovering_learning_result(outcome, language, source, one_based_line)?;
            (mapped.facts, mapped.column, mapped.problems)
        }
        None => (None, 1, Vec::new()),
    };
    if is_cancelled() {
        return None;
    }
    let statement_range = (profile.source_statement_range)(source, one_based_line, column);
    if is_cancelled() {
        return None;
    }
    let statement = statement_range
        .as_ref()
        .and_then(|range| source.get(range.clone()))
        .unwrap_or(line);
    let statement_column = if statement_range.is_some() {
        column
    } else {
        code_line
            .chars()
            .take_while(|character| character.is_whitespace())
            .count()
            + 1
    };
    let mut facts = facts.unwrap_or_else(unrecognized_facts);
    if facts.topic == LearningTopic::Call
        && facts
            .call
            .as_ref()
            .and_then(|call| catalog::lookup_library_call(language, call))
            .is_some()
    {
        facts.topic = LearningTopic::LibraryCall;
    }
    let rules = language.profile().teaching;
    let native_expression = matches!(
        facts.topic,
        LearningTopic::Decision
            | LearningTopic::Loop
            | LearningTopic::Assignment
            | LearningTopic::Output
            | LearningTopic::Return
            | LearningTopic::Input
    )
    .then(|| (profile.editor_expression)(source, one_based_line, statement_column))
    .flatten();
    if is_cancelled() {
        return None;
    }
    let expression = match facts.topic {
        LearningTopic::Decision
        | LearningTopic::Loop
        | LearningTopic::Assignment
        | LearningTopic::Output
        | LearningTopic::Return => native_expression
            .as_ref()
            .and_then(|expression| expression.text.clone()),
        LearningTopic::Program => context::nonempty(statement),
        _ => None,
    };
    let experiment_expression =
        if matches!(facts.topic, LearningTopic::Decision | LearningTopic::Loop) {
            native_expression.as_ref().and_then(|expression| {
                suggest_condition_change(
                    expression.text.as_deref()?,
                    expression.integer_range.clone()?,
                )
            })
        } else {
            None
        };
    let target = if facts.topic == LearningTopic::Input {
        native_expression
            .as_ref()
            .and_then(|expression| expression.target.clone())
            .or_else(|| {
                facts
                    .call
                    .as_ref()
                    .and_then(|call| nonempty_list(&call.arguments))
            })
            .or_else(|| {
                nonempty_list(
                    &facts
                        .variables
                        .iter()
                        .map(|v| v.name.clone())
                        .collect::<Vec<_>>(),
                )
            })
    } else {
        None
    };
    diagnostics::append_runtime_diagnostics(
        &mut problems,
        language,
        source,
        one_based_line,
        runtime_diagnostics,
    );
    if is_cancelled() {
        return None;
    }
    if rules.check_constants
        && facts.topic == LearningTopic::Decision
        && let Some(problem) = constant_condition_problem(
            source,
            statement,
            one_based_line,
            statement_column,
            language,
            &is_cancelled,
        )
    {
        problems.push(problem);
    }
    if rules.check_constants
        && facts.topic != LearningTopic::Variable
        && facts.topic != LearningTopic::Unrecognized
    {
        let index_problems = constant_index_problems(
            source,
            statement,
            one_based_line,
            statement_column,
            language,
            &is_cancelled,
        )?;
        problems.extend(index_problems);
    }
    if is_cancelled() {
        return None;
    }
    let output_line_break = if facts.topic == LearningTopic::Output {
        rules
            .output_line_break_at
            .and_then(|inspect| inspect(source, one_based_line, column))
    } else {
        None
    };
    Some(LearningHint {
        line: one_based_line.max(1),
        column,
        language,
        topic: facts.topic,
        output_line_break,
        name: facts.name,
        return_type: facts.return_type,
        target,
        parameters: facts.parameters,
        variables: facts.variables,
        expression,
        experiment_expression,
        call: facts.call,
        problems,
    })
}

struct RecoveringLearningResult {
    facts: Option<facts::LearningFacts>,
    column: usize,
    problems: Vec<LearningProblem>,
}

fn recovering_learning_result(
    outcome: SourceLineAnalysisOutcome,
    language: Language,
    source: &str,
    selected_line: usize,
) -> Option<RecoveringLearningResult> {
    match outcome {
        SourceLineAnalysisOutcome::Complete {
            analysis,
            diagnostics,
        } => {
            let selected_diagnostic = diagnostics.iter().find(|diagnostic| {
                diagnostic.line == selected_line
                    && diagnostic.kind
                        != crate::languages::model::SourceDiagnosticKind::StaticAnalysis
            });
            let column = selected_diagnostic
                .map(|diagnostic| diagnostic.column.max(1))
                .or_else(|| analysis.as_ref().map(|analysis| analysis.column))
                .unwrap_or(1);
            let facts = if selected_diagnostic.is_some() {
                None
            } else {
                analysis.map(learning_facts)
            };
            Some(RecoveringLearningResult {
                facts,
                column,
                problems: diagnostics::learning_diagnostic_problems(
                    language,
                    source,
                    selected_line,
                    diagnostics,
                ),
            })
        }
        SourceLineAnalysisOutcome::Incomplete { diagnostics } => {
            let column = diagnostics
                .iter()
                .find(|diagnostic| diagnostic.line == selected_line)
                .map_or(1, |diagnostic| diagnostic.column.max(1));
            let mut problems = diagnostics::learning_diagnostic_problems(
                language,
                source,
                selected_line,
                diagnostics,
            );
            problems.push(LearningProblem {
                kind: LearningProblemKind::Analysis,
                severity: LearningSeverity::Warning,
                line: selected_line.max(1),
                column: 1,
                text: LearningProblemText::AnalysisIncomplete,
                message:
                    "A análise foi interrompida antes de recuperar toda a estrutura do programa."
                        .to_owned(),
                suggestion: None,
            });
            Some(RecoveringLearningResult {
                facts: None,
                column,
                problems,
            })
        }
        SourceLineAnalysisOutcome::Cancelled => None,
    }
}

#[cfg(test)]
mod recovering_adapter_tests {
    use super::*;
    use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

    #[test]
    fn cancellation_after_the_adapter_discards_its_result() {
        let cancelled = std::cell::Cell::new(false);
        let mut adapter = |_: &str, _: usize, _: &dyn Fn() -> bool| {
            cancelled.set(true);
            SourceLineAnalysisOutcome::Complete {
                analysis: None,
                diagnostics: Vec::new(),
            }
        };
        assert!(
            learning_hint_with_adapter(
                "escreva 1",
                1,
                Language::Potigol,
                &[],
                || cancelled.get(),
                Some(&mut adapter),
            )
            .is_none()
        );
        assert!(cancelled.get());
    }

    #[test]
    fn large_source_analysis_measurements() {
        if std::env::var_os("POTOO_MEASURE_LARGE").is_none() {
            return;
        }
        use std::time::Instant;

        let line = "    escreva(\"teste\")\n";
        for bytes in [100_000, 1_000_000, 5_000_000] {
            let source = format!(
                "programa {{\n  funcao inicio() {{\n{}  }}\n}}\n",
                line.repeat(bytes / line.len())
            );
            let start = Instant::now();
            let diagnostics = crate::features::diagnostics::analyze(
                1,
                "sample.por",
                None,
                Language::Portugol,
                &source,
            );
            let diagnostic_time = start.elapsed();
            let start = Instant::now();
            let hint =
                learning_hint_with_runtime_cancellable(&source, 4, Language::Portugol, &[], || {
                    false
                })
                .expect("analysis completes");
            let learning_time = start.elapsed();
            assert!(
                diagnostics.is_empty(),
                "unexpected diagnostics: {diagnostics:?}"
            );
            std::hint::black_box(hint);
            eprintln!(
                "bytes={} diagnostics={diagnostic_time:?} learning={learning_time:?}",
                source.len()
            );
        }
    }

    #[test]
    fn revision_analysis_measurement_and_cancellation() {
        use std::cell::Cell;
        use std::time::Instant;

        let source = format!(
            "programa {{\n funcao inicio() {{\n inteiro valor = 1\n{} }}\n}}\n",
            " escreva(valor)\n".repeat(100)
        );
        let cancelled = Cell::new(false);
        assert!(
            learning_hint_with_runtime_cancellable(&source, 4, Language::Portugol, &[], || {
                cancelled.get()
            })
            .is_some()
        );
        cancelled.set(true);
        assert!(
            learning_hint_with_runtime_cancellable(&source, 4, Language::Portugol, &[], || {
                cancelled.get()
            })
            .is_none()
        );
        if std::env::var_os("POTOO_MEASURE_ANALYSIS").is_none() {
            return;
        }
        let mut samples = Vec::new();
        for _ in 0..7 {
            let start = Instant::now();
            let diagnostics = crate::features::diagnostics::analyze(
                1,
                "sample.por",
                None,
                Language::Portugol,
                &source,
            );
            let diagnostic_time = start.elapsed();
            let start = Instant::now();
            let hint =
                learning_hint_with_runtime_cancellable(&source, 4, Language::Portugol, &[], || {
                    false
                })
                .unwrap();
            std::hint::black_box((diagnostics, hint));
            samples.push((diagnostic_time, start.elapsed()));
        }
        eprintln!(
            "source bytes: {}; diagnostics and learning samples: {samples:?}",
            source.len()
        );
    }

    #[test]
    fn incomplete_recovery_keeps_selected_diagnostic_and_adds_an_analysis_warning() {
        let mapped = recovering_learning_result(
            SourceLineAnalysisOutcome::Incomplete {
                diagnostics: vec![SourceDiagnostic {
                    kind: SourceDiagnosticKind::Syntax,
                    message: "erro sintático".to_owned(),
                    line: 2,
                    column: 3,
                    byte_range: None,
                }],
            },
            Language::Portugol,
            "programa {\n @\n}",
            2,
        )
        .expect("incomplete analysis is shown");

        assert!(mapped.facts.is_none());
        assert_eq!(mapped.column, 3);
        assert!(mapped.problems.iter().any(|problem| {
            problem.kind == LearningProblemKind::Syntax
                && problem.severity == LearningSeverity::Error
                && problem.line == 2
                && problem.column == 3
        }));
        assert!(mapped.problems.iter().any(|problem| {
            problem.kind == LearningProblemKind::Analysis
                && problem.severity == LearningSeverity::Warning
                && problem.line == 2
                && problem.text == LearningProblemText::AnalysisIncomplete
        }));
    }

    #[test]
    fn cancelled_recovery_produces_no_learning_result() {
        assert!(
            recovering_learning_result(
                SourceLineAnalysisOutcome::Cancelled,
                Language::Portugol,
                "programa {}",
                1,
            )
            .is_none()
        );
    }

    #[test]
    fn complete_recovery_keeps_facts_and_only_diagnostics_for_the_selected_line() {
        let mapped = recovering_learning_result(
            SourceLineAnalysisOutcome::Complete {
                analysis: Some(SourceLineAnalysis {
                    line: 3,
                    column: 4,
                    construct: SourceConstruct::Output,
                    name: None,
                    return_type: None,
                    parameters: Vec::new(),
                    variables: Vec::new(),
                    call: None,
                }),
                diagnostics: vec![
                    SourceDiagnostic {
                        kind: SourceDiagnosticKind::Syntax,
                        message: "erro em outra linha".to_owned(),
                        line: 1,
                        column: 1,
                        byte_range: None,
                    },
                    SourceDiagnostic {
                        kind: SourceDiagnosticKind::Syntax,
                        message: "erro em linha anterior".to_owned(),
                        line: 2,
                        column: 4,
                        byte_range: None,
                    },
                ],
            },
            Language::Portugol,
            "programa {\n @\n escreva(1)\n}",
            3,
        )
        .expect("complete analysis is shown");

        assert_eq!(mapped.column, 4);
        assert_eq!(
            mapped.facts.expect("AST facts").topic,
            LearningTopic::Output
        );
        assert!(mapped.problems.is_empty());

        let selected_error = recovering_learning_result(
            SourceLineAnalysisOutcome::Complete {
                analysis: Some(SourceLineAnalysis {
                    line: 2,
                    column: 4,
                    construct: SourceConstruct::Output,
                    name: None,
                    return_type: None,
                    parameters: Vec::new(),
                    variables: Vec::new(),
                    call: None,
                }),
                diagnostics: vec![SourceDiagnostic {
                    kind: SourceDiagnosticKind::Syntax,
                    message: "erro nesta linha".to_owned(),
                    line: 2,
                    column: 4,
                    byte_range: None,
                }],
            },
            Language::Portugol,
            "programa {\n @\n}",
            2,
        )
        .expect("selected error remains visible");
        assert!(selected_error.facts.is_none());
        assert_eq!(selected_error.problems.len(), 1);
        assert_eq!(selected_error.problems[0].line, 2);
    }
}
