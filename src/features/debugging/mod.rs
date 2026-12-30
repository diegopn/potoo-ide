use crate::features::execution::{DiagnosticKind, ExecutionDiagnostic};
use crate::languages::model::Language;

pub(crate) fn is_available(language: Language) -> bool {
    language.profile().step_debugging.is_some()
}

pub(crate) fn diagnostic_location(diagnostics: &[ExecutionDiagnostic]) -> Option<(usize, usize)> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.kind != DiagnosticKind::Runtime)
        .filter_map(|diagnostic| diagnostic.location)
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_interpreters_expose_step_debugging() {
        for language in [Language::PseInt, Language::Sl, Language::ApCsp] {
            assert!(is_available(language), "{language:?}");
        }
    }

    #[test]
    fn diagnostic_location_uses_the_earliest_static_diagnostic_and_ignores_runtime_errors() {
        let diagnostics = [
            ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: "second".to_owned(),
                location: Some((4, 2)),
            },
            ExecutionDiagnostic {
                kind: DiagnosticKind::Runtime,
                message: "runtime".to_owned(),
                location: Some((1, 1)),
            },
            ExecutionDiagnostic {
                kind: DiagnosticKind::Lexical,
                message: "first".to_owned(),
                location: Some((2, 7)),
            },
        ];

        assert_eq!(diagnostic_location(&diagnostics), Some((2, 7)));
        assert_eq!(diagnostic_location(&[]), None);
    }
}
