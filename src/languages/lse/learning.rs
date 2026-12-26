use crate::languages::model::{SourceConstruct, SourceLineAnalysisOutcome};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    let outcome = crate::languages::support::basic_learning_adapter(
        source,
        one_based_line,
        is_cancelled,
        super::diagnostics::analyze,
        classify_line,
    );
    crate::languages::pseudolanguage_learning::enrich(
        outcome,
        source,
        one_based_line,
        crate::languages::model::Language::Lse,
    )
}

fn classify_line(code: &str) -> (SourceConstruct, Option<String>) {
    let Some(body) = super::views::statement(code) else {
        return (SourceConstruct::Unrecognized, None);
    };
    let upper = body.to_ascii_uppercase();
    let first = upper.split_whitespace().next().unwrap_or_default();
    let construct = match first {
        "AFFICHER" => SourceConstruct::Output,
        "LIRE" => SourceConstruct::Input,
        "SI" => SourceConstruct::Decision,
        "FAIRE" => SourceConstruct::Loop,
        "TANT" if upper.starts_with("TANT QUE ") => SourceConstruct::Loop,
        "ALLER" if upper.starts_with("ALLER EN ") => SourceConstruct::Other,
        "LIBERER" | "GARER" | "CHARGER" | "MOTIF" | "TRACE" | "INSERER" | "CADRER"
        | "TRANSFERER" | "MARGER" | "ALLUMER" | "ETEINDRE" | "NETTOYER" | "CIBLE" => {
            SourceConstruct::Call
        }
        "CHAINE" | "BOOLEEN" | "TABLEAU" | "FORME" | "PAGE" => SourceConstruct::VariableDeclaration,
        "PROCEDURE" => SourceConstruct::Procedure,
        "RETOUR" | "RESULTAT" => SourceConstruct::Return,
        _ if body.starts_with('&') => SourceConstruct::Call,
        _ if body.contains('←') || body.contains("<-") || body.contains('_') => {
            SourceConstruct::Assignment
        }
        _ => return (SourceConstruct::Unrecognized, None),
    };
    (construct, Some(first.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_numbered_lines_and_ignores_comments() {
        assert_eq!(classify_line("10 AFFICHER 42").0, SourceConstruct::Output);
        assert_eq!(
            classify_line("20 * commentaire").0,
            SourceConstruct::Unrecognized
        );
        assert_eq!(classify_line("30 X <- 1").0, SourceConstruct::Assignment);
    }

    #[test]
    fn classifies_lse_commands_before_assignment_operators() {
        for (line, expected) in [
            ("10 FAIRE 30 TANT QUE X < 3", SourceConstruct::Loop),
            ("20 TANT QUE X < 3", SourceConstruct::Loop),
            ("30 ALLER EN 10", SourceConstruct::Other),
            ("40 MOTIF 1 = F", SourceConstruct::Call),
            ("50 TRACE F", SourceConstruct::Call),
            ("60 LIBERER T", SourceConstruct::Call),
            ("70 GARER T, 1, 'file'", SourceConstruct::Call),
            ("80 CHARGER T, 1, 'file'", SourceConstruct::Call),
            ("90 AFFICHER 'a; b'", SourceConstruct::Output),
            ("100 * ALLER EN 10", SourceConstruct::Unrecognized),
        ] {
            assert_eq!(classify_line(line).0, expected, "{line}");
        }
    }

    #[test]
    fn profile_adapter_preserves_numbered_jump_and_ignores_comments() {
        let source = "10 * commentaire\n20 ALLER EN 30\n30 AFFICHER 'a; b'\n40 TERMINER";
        for (line, expected) in [(2, SourceConstruct::Other), (3, SourceConstruct::Output)] {
            let SourceLineAnalysisOutcome::Complete {
                analysis: Some(analysis),
                ..
            } = profile_adapter(source, line, &|| false)
            else {
                panic!("missing analysis for line {line}");
            };
            assert_eq!(analysis.construct, expected);
            assert_eq!(analysis.line, line);
        }
    }
}
