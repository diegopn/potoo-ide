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
        crate::languages::model::Language::AlgoBox,
    )
}

fn classify_line(code: &str) -> (SourceConstruct, Option<String>) {
    let line = code.trim();
    let upper = line.to_ascii_uppercase();
    if upper.starts_with("AFFICHER*") || upper.starts_with("AFFICHERCALCUL*") {
        let command = if upper.starts_with("AFFICHERCALCUL*") {
            "AFFICHERCALCUL*"
        } else {
            "AFFICHER*"
        };
        return (SourceConstruct::Output, Some(command.to_owned()));
    }
    for (prefix, construct) in [
        ("DEBUT_ALGORITHME", SourceConstruct::Program),
        ("VARIABLES", SourceConstruct::VariableDeclaration),
        ("FONCTION", SourceConstruct::Function),
        ("AFFICHERCALCUL", SourceConstruct::Output),
        ("AFFICHER", SourceConstruct::Output),
        ("LIRE", SourceConstruct::Input),
        ("SI ", SourceConstruct::Decision),
        ("POUR ", SourceConstruct::Loop),
        ("TANT_QUE ", SourceConstruct::Loop),
        ("RENVOYER", SourceConstruct::Return),
        ("APPELER_FONCTION", SourceConstruct::Call),
    ] {
        if upper == prefix.trim_end() || upper.starts_with(prefix) {
            return (construct, Some(prefix.trim().to_owned()));
        }
    }
    if let Some((target, _)) = upper.split_once(" PREND_LA_VALEUR ") {
        let length = target.len();
        return (
            SourceConstruct::Assignment,
            Some(line[..length].trim().to_owned()),
        );
    }
    if upper.contains(" EST_DU_TYPE ") {
        return (SourceConstruct::VariableDeclaration, None);
    }
    (SourceConstruct::Unrecognized, None)
}
