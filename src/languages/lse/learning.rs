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
}
