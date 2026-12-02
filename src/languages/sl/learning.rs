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
    let lower = line.to_lowercase();
    for (prefix, construct) in [
        ("programa", SourceConstruct::Program),
        ("funcion ", SourceConstruct::Function),
        ("subrutina ", SourceConstruct::Procedure),
        ("procedimiento ", SourceConstruct::Procedure),
        ("imprimir", SourceConstruct::Output),
        ("leer", SourceConstruct::Input),
        ("si ", SourceConstruct::Decision),
        ("eval", SourceConstruct::Decision),
        ("mientras ", SourceConstruct::Loop),
        ("repetir", SourceConstruct::Loop),
        ("desde ", SourceConstruct::Loop),
        ("retorna", SourceConstruct::Return),
    ] {
        if lower == prefix.trim_end() || lower.starts_with(prefix) {
            return (construct, Some(prefix.trim().to_owned()));
        }
    }
    if lower.starts_with("var ") || lower.starts_with("const ") || line.contains(':') {
        return (SourceConstruct::VariableDeclaration, None);
    }
    if let Some((target, _)) = line.split_once('=')
        && identifier(target.trim())
    {
        return (SourceConstruct::Assignment, Some(target.trim().to_owned()));
    }
    if line.contains('(') {
        let name = line.split('(').next().unwrap_or_default().trim();
        if !name.is_empty() {
            return (SourceConstruct::Call, Some(name.to_owned()));
        }
    }
    (SourceConstruct::Unrecognized, None)
}

fn identifier(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}
