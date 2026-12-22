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
        crate::languages::model::Language::Cambridge,
    )
}

fn classify_line(code: &str) -> (SourceConstruct, Option<String>) {
    let line = code.trim();
    let keyword = line.split_whitespace().next().unwrap_or_default();
    let construct = match keyword.to_ascii_uppercase().as_str() {
        "DECLARE" | "CONSTANT" => SourceConstruct::VariableDeclaration,
        "PROCEDURE" => SourceConstruct::Procedure,
        "FUNCTION" => SourceConstruct::Function,
        "OUTPUT" => SourceConstruct::Output,
        "INPUT" => SourceConstruct::Input,
        "IF" | "CASE" => SourceConstruct::Decision,
        "FOR" | "WHILE" | "REPEAT" => SourceConstruct::Loop,
        "RETURN" => SourceConstruct::Return,
        "CALL" => SourceConstruct::Call,
        _ if line.contains("<-") || line.contains('←') => {
            let target = line
                .split_once("<-")
                .or_else(|| line.split_once('←'))
                .map(|(target, _)| target.trim().to_owned());
            return (SourceConstruct::Assignment, target);
        }
        _ => return (SourceConstruct::Unrecognized, None),
    };
    (construct, Some(keyword.to_ascii_lowercase()))
}
