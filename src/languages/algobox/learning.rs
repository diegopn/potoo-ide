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
    let line = super::debug_trace::source_body(code);
    let upper = line.to_ascii_uppercase();
    if let Some(command) = upper.split_whitespace().next()
        && (matches!(command, "PAUSE" | "EFFACER_GRAPHIQUE")
            || command == "TRACER_POINT"
            || command == "TRACER_SEGMENT"
            || command.starts_with("TRACER_POINT_")
            || command.starts_with("TRACER_SEGMENT_"))
    {
        return (SourceConstruct::Call, Some(command.to_owned()));
    }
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

#[cfg(test)]
mod tests {
    use crate::features::learning::{LearningTopic, learning_copy, learning_hint};
    use crate::languages::model::Language;
    use crate::localization::UiLanguage;

    #[test]
    fn algobox_graphics_and_pause_have_pedagogical_guidance() {
        let source = "VARIABLES\nDEBUT_ALGORITHME\nTRACER_POINT (1, 2)\nTRACER_SEGMENT_Rouge (1, 2) -> (3, 4)\nEFFACER_GRAPHIQUE\nPAUSE\nAFFICHER* \"TRACER_POINT PAUSE\"\nFIN_ALGORITHME\n";
        for line in 3..=6 {
            let hint = learning_hint(source, line, Language::AlgoBox);
            assert_eq!(hint.topic, LearningTopic::Call, "{hint:?}");
            for language in UiLanguage::ALL {
                let (explanation, concept, experiment) = learning_copy(&hint, language);
                assert!(!explanation.is_empty() && !concept.is_empty() && !experiment.is_empty());
            }
        }
        assert_eq!(
            learning_hint(source, 7, Language::AlgoBox).topic,
            LearningTopic::Output
        );
        assert_eq!(
            super::classify_line("     ").0,
            crate::languages::model::SourceConstruct::Unrecognized
        );
    }
}
