use crate::languages::model::{SourceConstruct, SourceLineAnalysisOutcome};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    crate::languages::support::basic_learning_adapter(
        source,
        one_based_line,
        is_cancelled,
        super::diagnostics::analyze,
        classify_line,
    )
}

fn classify_line(code: &str) -> (SourceConstruct, Option<String>) {
    let line = code.trim();
    let word = crate::languages::completion::identifier_at_start(line);
    let upper = word.to_ascii_uppercase();
    for (keyword, construct) in [
        ("PROCEDURE", SourceConstruct::Procedure),
        ("DISPLAY", SourceConstruct::Output),
        ("INPUT", SourceConstruct::Input),
        ("IF", SourceConstruct::Decision),
        ("REPEAT", SourceConstruct::Loop),
        ("FOR", SourceConstruct::Loop),
        ("RETURN", SourceConstruct::Return),
    ] {
        if upper == keyword {
            return (construct, Some(keyword.to_ascii_lowercase()));
        }
    }
    if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
        let target = target.trim();
        return (
            SourceConstruct::Assignment,
            (!target.is_empty()).then(|| target.to_owned()),
        );
    }
    if line.contains('(') {
        let name = line.split('(').next().unwrap_or_default().trim();
        if !name.is_empty() {
            return (SourceConstruct::Call, Some(name.to_owned()));
        }
    }
    (SourceConstruct::Unrecognized, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_list_robot_and_selection_without_matching_identifier_prefixes() {
        for name in ["APPEND", "INSERT", "REMOVE", "CAN_MOVE", "MOVE_FORWARD"] {
            let (kind, symbol) = classify_line(&format!("{name}(items)"));
            assert_eq!(kind, SourceConstruct::Call);
            assert_eq!(symbol.as_deref(), Some(name));
        }
        assert_eq!(classify_line("IF (ready) {").0, SourceConstruct::Decision);
        assert_eq!(classify_line("REPEAT 2 TIMES {").0, SourceConstruct::Loop);
        assert_eq!(
            classify_line("displayCount ← 1").0,
            SourceConstruct::Assignment
        );
        assert_eq!(
            classify_line("inputValues ← []").0,
            SourceConstruct::Assignment
        );
        assert_eq!(classify_line("  ").0, SourceConstruct::Unrecognized);
    }
}
