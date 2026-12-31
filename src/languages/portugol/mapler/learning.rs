use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind, SourceLineAnalysisOutcome};
use potoo_mapler_interpreter::{Diagnostic, DiagnosticKind};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    let Some(inspection) =
        potoo_mapler_interpreter::editor_analysis(source, one_based_line, is_cancelled)
    else {
        return SourceLineAnalysisOutcome::Cancelled;
    };
    let diagnostics = inspection
        .diagnostics
        .into_iter()
        .map(to_source_diagnostic)
        .collect();
    if !inspection.complete {
        return SourceLineAnalysisOutcome::Incomplete { diagnostics };
    }
    let analysis = inspection
        .line
        .map(|line| crate::languages::editor::map_editor_line!(potoo_mapler_interpreter, line));
    SourceLineAnalysisOutcome::Complete {
        analysis,
        diagnostics,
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
mod tests {
    use crate::features::learning::{LearningTopic, learning_hint};
    use crate::languages::model::{Language, SourceConstruct, SourceLineAnalysisOutcome};

    use super::profile_adapter;

    #[test]
    fn mapler_analyzes_module_bodies_and_global_vector_bounds() {
        let source = r#"variaveis
  i: inteiro;
  dados: vetor [2..4] de inteiro;
  mostrar: modulo;
inicio
  mostrar;
fim.
modulo mostrar;
  para i de 2 ate 4 passo 1 faca
    dados[i] <- i;
    escrever dados[i];
  fim para;
fim modulo;
"#;
        for (line, construct, name) in [
            (3, SourceConstruct::VariableDeclaration, None),
            (6, SourceConstruct::Call, Some("mostrar")),
            (8, SourceConstruct::Procedure, Some("mostrar")),
            (9, SourceConstruct::Loop, Some("para")),
            (10, SourceConstruct::Assignment, Some("dados")),
            (11, SourceConstruct::Output, Some("escrever")),
        ] {
            let outcome = profile_adapter(source, line, &|| false);
            let SourceLineAnalysisOutcome::Complete {
                analysis: Some(analysis),
                diagnostics,
            } = outcome
            else {
                panic!("expected analysis for line {line}: {outcome:?}");
            };
            assert!(diagnostics.is_empty());
            assert_eq!(analysis.construct, construct);
            assert_eq!(analysis.name.as_deref(), name);
            if line == 3 {
                assert_eq!(
                    analysis.variables[0].dimensions,
                    vec![crate::languages::model::SourceDimension {
                        lower_bound: Some(2),
                        upper_bound: Some(4),
                    }]
                );
            }
        }
    }

    #[test]
    fn recognizes_mapler_output_and_module_calls() {
        let source = "variaveis\n  x: inteiro;\ninicio\n  escrever \"Olá\";\nfim.";
        assert_eq!(
            learning_hint(source, 4, Language::Mapler).topic,
            LearningTopic::Output
        );
    }

    #[test]
    fn shared_learning_recovery_preserves_mapler_error_kinds_and_later_lines() {
        let cases = [
            (
                "variaveis\nx: inteiro;\ninicio\n@;\nescrever \"depois\";\nfim.",
                4,
                5,
                potoo_mapler_interpreter::DiagnosticKind::Lexical,
            ),
            (
                "variaveis\nx inteiro;\ninicio\nescrever \"depois\";\nfim.",
                2,
                4,
                potoo_mapler_interpreter::DiagnosticKind::Syntax,
            ),
        ];

        for (source, error_line, analysis_line, expected_kind) in cases {
            let expected = potoo_mapler_interpreter::parse(source)
                .expect_err("the fixture has one original parser diagnostic")
                .remove(0);
            assert_eq!(expected.kind, expected_kind);
            let outcome = profile_adapter(source, analysis_line, &|| false);
            let SourceLineAnalysisOutcome::Complete {
                analysis: Some(analysis),
                diagnostics,
            } = outcome
            else {
                panic!("recovery should analyze a valid later line: {outcome:?}");
            };

            assert_eq!(analysis.construct, SourceConstruct::Output);
            let recovered_diagnostic = diagnostics
                .iter()
                .find(|diagnostic| diagnostic.line == error_line)
                .expect("the original error remains visible after recovery");
            assert_eq!(recovered_diagnostic.message, expected.message);
            assert_eq!(recovered_diagnostic.column, expected.column);
            assert_eq!(recovered_diagnostic.byte_range, None);
            assert_eq!(
                recovered_diagnostic.kind,
                match expected_kind {
                    potoo_mapler_interpreter::DiagnosticKind::Lexical => {
                        crate::languages::model::SourceDiagnosticKind::Lexical
                    }
                    potoo_mapler_interpreter::DiagnosticKind::Syntax => {
                        crate::languages::model::SourceDiagnosticKind::Syntax
                    }
                    _ => unreachable!("the fixture covers lexical and syntax errors only"),
                }
            );
        }
    }
}
