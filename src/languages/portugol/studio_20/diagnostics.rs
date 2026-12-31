use crate::features::source::recover_parse;
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

use potoo_portugol_interpreter::{Diagnostic, DiagnosticKind, parse};

// Bound repeated full-file parses on incomplete documents.
const MAX_DIAGNOSTIC_MASKS: usize = 8;

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    let mut masks = 0;
    let recovered = recover_parse(
        source,
        parse,
        |diagnostic: &Diagnostic| (diagnostic.line, diagnostic.column),
        |candidate, line, column| {
            if masks == MAX_DIAGNOSTIC_MASKS {
                return None;
            }
            let masked =
                super::syntax_analysis::views::mask_diagnostic_statement(candidate, line, column)?;
            masks += 1;
            Some(masked)
        },
        || false,
    );
    recovered.diagnostics.into_iter().map(convert).collect()
}

fn convert(diagnostic: Diagnostic) -> SourceDiagnostic {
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
    use super::*;

    #[test]
    fn independent_errors_preserve_original_unicode_locations() {
        let source = "programa {\n funcao inicio() {\n  cadeia a = \"ação\" + @\n  escreva(\"válido\")\n  inteiro outro = @\n }\n}";
        let original = parse(source).unwrap_err().remove(0);
        let diagnostics = analyze(source);
        assert_eq!(diagnostics.first(), Some(&convert(original)));
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
        let line = source.lines().nth(2).unwrap();
        let column = line.chars().position(|c| c == '@').unwrap() + 1;
        assert_eq!((diagnostics[0].line, diagnostics[0].column), (3, column));
        assert_eq!((diagnostics[1].line, diagnostics[1].column), (5, 19));
        assert!(
            diagnostics
                .iter()
                .all(|d| d.kind == SourceDiagnosticKind::Lexical)
        );
    }

    #[test]
    fn independent_syntax_errors_are_reported_without_valid_line_errors() {
        let source = "programa {\n funcao inicio() {\n  inteiro a = 1 + * 2\n  escreva(\"ok\")\n  inteiro b = 3 + * 4\n }\n}";
        let diagnostics = analyze(source);
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
        assert_eq!(
            diagnostics[0],
            convert(parse(source).unwrap_err().remove(0))
        );
        assert_eq!((diagnostics[0].line, diagnostics[1].line), (3, 5));
        assert!(
            diagnostics
                .iter()
                .all(|d| d.kind == SourceDiagnosticKind::Syntax)
        );
    }

    #[test]
    fn valid_and_ambiguous_sources_do_not_gain_diagnostics() {
        let valid = "programa {\n funcao inicio() {\n  escreva(\"ação\")\n }\n}";
        assert!(analyze(valid).is_empty());
        let incomplete = "programa {\n funcao inicio() {\n  inteiro a =\n }\n}";
        let diagnostics = analyze(incomplete);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(
            diagnostics[0],
            convert(parse(incomplete).unwrap_err().remove(0))
        );
    }

    #[test]
    fn recovery_stops_at_structural_errors_and_is_bounded() {
        let structural = "programa {\n funcao inicio() {\n  escreva(\"ok\")\n }";
        assert_eq!(analyze(structural).len(), 1);
        let mut source = String::from("programa {\n funcao inicio() {\n");
        for _ in 0..20 {
            source.push_str("  inteiro a = @\n");
        }
        source.push_str(" }\n}");
        assert_eq!(analyze(&source).len(), MAX_DIAGNOSTIC_MASKS + 1);
    }
}
