use crate::features::source::{RecoveryStatus, SourceIndex, recover_parse};
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind, SourceLineAnalysisOutcome};

use potoo_visualg_interpreter::{Diagnostic, DiagnosticKind, parse};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let source_index = SourceIndex::new(source);
    if one_based_line == 0 || one_based_line > source_index.line_count() {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }

    let recovered = recover_parse(
        source,
        parse,
        |diagnostic: &Diagnostic| (diagnostic.line, diagnostic.column),
        crate::languages::portugol::visualg::syntax_analysis::views::mask_diagnostic_statement,
        || is_cancelled(),
    );
    let diagnostics = recovered
        .diagnostics
        .into_iter()
        .map(to_source_diagnostic)
        .collect::<Vec<_>>();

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
                potoo_visualg_interpreter::editor_line(&program, source, one_based_line).map(
                    |line| {
                        crate::languages::editor::map_editor_line!(potoo_visualg_interpreter, line)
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
        DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
    };
    SourceDiagnostic::at_line(kind, diagnostic.message, diagnostic.line, diagnostic.column)
}

#[cfg(test)]
mod bounds_tests {
    use super::*;
    use crate::languages::model::{SourceConstruct, SourceDimension};

    #[test]
    fn visualg_learning_preserves_parameter_bounds_and_nested_return_types() {
        let source = r#"algoritmo "limites"
funcao soma(var dados: vetor[-2..1, 4..6] de inteiro): inteiro
var
  local: vetor[0..2] de inteiro
inicio
  se verdadeiro entao
    retorne dados[-2, 4]
  fimse
fimfuncao
inicio
  escreva(soma)
fimalgoritmo
"#;
        let program = parse(source).unwrap();
        let routine = potoo_visualg_interpreter::editor_line(&program, source, 2)
            .map(|line| crate::languages::editor::map_editor_line!(potoo_visualg_interpreter, line))
            .unwrap();
        assert!(routine.parameters[0].by_reference);
        assert_eq!(
            routine.parameters[0].dimensions,
            [
                SourceDimension {
                    lower_bound: Some(-2),
                    upper_bound: Some(1)
                },
                SourceDimension {
                    lower_bound: Some(4),
                    upper_bound: Some(6)
                },
            ]
        );
        let Some(return_line) =
            potoo_visualg_interpreter::editor_line(&program, source, 7).map(|line| {
                crate::languages::editor::map_editor_line!(potoo_visualg_interpreter, line)
            })
        else {
            panic!("nested return should be recognized");
        };
        assert_eq!(return_line.construct, SourceConstruct::Return);
        assert_eq!(return_line.return_type.as_deref(), Some("inteiro"));
    }

    #[test]
    fn visualg_native_index_analysis_omits_shadowed_names() {
        let source = r#"algoritmo "escopos"
var
  dados: vetor[1..3] de inteiro
procedimento mudar(var dados: inteiro)
inicio
  dados <- 4
fimprocedimento
inicio
  dados[1] <- 2
fimalgoritmo
"#;
        assert!(potoo_visualg_interpreter::constant_index_violations(source).is_empty());
    }
}
