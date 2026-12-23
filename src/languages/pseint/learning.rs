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
        ("función", SourceConstruct::Function),
        ("subproceso", SourceConstruct::Procedure),
        ("definir", SourceConstruct::VariableDeclaration),
        ("dimension", SourceConstruct::VariableDeclaration),
        ("escribir", SourceConstruct::Output),
        ("imprimir", SourceConstruct::Output),
        ("mostrar", SourceConstruct::Output),
        ("informar", SourceConstruct::Output),
        ("leer", SourceConstruct::Input),
        ("si ", SourceConstruct::Decision),
        ("segun ", SourceConstruct::Decision),
        ("según ", SourceConstruct::Decision),
        ("mientras ", SourceConstruct::Loop),
        ("para ", SourceConstruct::Loop),
        ("repetir", SourceConstruct::Loop),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_output_selection_and_accented_functions() {
        for (line, expected) in [
            ("MoStRaR x", SourceConstruct::Output),
            ("Informar x", SourceConstruct::Output),
            ("Según x Hacer", SourceConstruct::Decision),
            ("Función resultado <- sumar(x)", SourceConstruct::Function),
        ] {
            assert_eq!(classify_line(line).0, expected, "{line}");
        }
        assert_eq!(classify_line("Retornar x").0, SourceConstruct::Unrecognized);
    }
}
