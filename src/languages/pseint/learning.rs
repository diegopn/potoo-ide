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
        ("algoritmo", SourceConstruct::Program),
        ("proceso", SourceConstruct::Program),
        ("funcion", SourceConstruct::Function),
        ("subproceso", SourceConstruct::Procedure),
        ("definir", SourceConstruct::VariableDeclaration),
        ("dimension", SourceConstruct::VariableDeclaration),
        ("escribir", SourceConstruct::Output),
        ("leer", SourceConstruct::Input),
        ("si ", SourceConstruct::Decision),
        ("mientras ", SourceConstruct::Loop),
        ("para ", SourceConstruct::Loop),
        ("repetir", SourceConstruct::Loop),
        ("retornar", SourceConstruct::Return),
    ] {
        if lower == prefix.trim_end() || lower.starts_with(prefix) {
            return (construct, Some(prefix.trim().to_owned()));
        }
    }
    if line.contains("<-") {
        let target = line.split_once("<-").map(|(target, _)| target.trim());
        return (
            SourceConstruct::Assignment,
            target
                .filter(|target| !target.is_empty())
                .map(str::to_owned),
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
