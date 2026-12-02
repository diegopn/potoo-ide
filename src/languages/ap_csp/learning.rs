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
    let upper = line.to_ascii_uppercase();
    for (prefix, construct) in [
        ("PROCEDURE ", SourceConstruct::Procedure),
        ("DISPLAY", SourceConstruct::Output),
        ("INPUT", SourceConstruct::Input),
        ("IF ", SourceConstruct::Decision),
        ("REPEAT", SourceConstruct::Loop),
        ("WHILE ", SourceConstruct::Loop),
        ("FOR ", SourceConstruct::Loop),
        ("RETURN", SourceConstruct::Return),
    ] {
        if upper == prefix.trim_end() || upper.starts_with(prefix) {
            return (construct, Some(prefix.trim().to_ascii_lowercase()));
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
