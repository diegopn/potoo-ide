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
        crate::languages::model::Language::Glossa,
    )
}

fn classify_line(code: &str) -> (SourceConstruct, Option<String>) {
    let code = code.split('!').next().unwrap_or_default().trim();
    let upper = code.to_uppercase();
    let word = upper
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_end_matches(':');
    let construct = match word {
        "ΠΡΟΓΡΑΜΜΑ" => SourceConstruct::Program,
        "ΣΥΝΑΡΤΗΣΗ" => SourceConstruct::Function,
        "ΔΙΑΔΙΚΑΣΙΑ" => SourceConstruct::Procedure,
        "ΣΤΑΘΕΡΕΣ" | "ΜΕΤΑΒΛΗΤΕΣ" | "ΑΚΕΡΑΙΕΣ" | "ΠΡΑΓΜΑΤΙΚΕΣ" | "ΧΑΡΑΚΤΗΡΕΣ" | "ΛΟΓΙΚΕΣ" => {
            SourceConstruct::VariableDeclaration
        }
        "ΓΡΑΨΕ" => SourceConstruct::Output,
        "ΔΙΑΒΑΣΕ" => SourceConstruct::Input,
        "ΑΝ" | "ΕΠΙΛΕΞΕ" => SourceConstruct::Decision,
        "ΟΣΟ" | "ΓΙΑ" | "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" => SourceConstruct::Loop,
        "ΚΑΛΕΣΕ" => SourceConstruct::Call,
        _ if code.contains("<-") || code.contains('←') => {
            let name = code
                .split_once("<-")
                .or_else(|| code.split_once('←'))
                .map(|(name, _)| name.trim().to_owned());
            return (SourceConstruct::Assignment, name);
        }
        _ => return (SourceConstruct::Unrecognized, None),
    };
    (construct, Some(word.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_greek_statements_and_assignments() {
        assert_eq!(classify_line("γραψε τιμή").0, SourceConstruct::Output);
        assert_eq!(
            classify_line("! ΓΡΑΨΕ τιμή").0,
            SourceConstruct::Unrecognized
        );
        assert_eq!(classify_line("τιμή <- 1").0, SourceConstruct::Assignment);
    }
}
