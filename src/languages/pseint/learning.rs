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
        ("subalgoritmo", SourceConstruct::Procedure),
        ("definir", SourceConstruct::VariableDeclaration),
        ("dimension", SourceConstruct::VariableDeclaration),
        ("dimensión", SourceConstruct::VariableDeclaration),
        ("escribir", SourceConstruct::Output),
        ("imprimir", SourceConstruct::Output),
        ("mostrar", SourceConstruct::Output),
        ("informar", SourceConstruct::Output),
        ("leer", SourceConstruct::Input),
        ("si", SourceConstruct::Decision),
        ("segun", SourceConstruct::Decision),
        ("según", SourceConstruct::Decision),
        ("mientras", SourceConstruct::Loop),
        ("para", SourceConstruct::Loop),
        ("paracada", SourceConstruct::Loop),
        ("repetir", SourceConstruct::Loop),
    ] {
        if lower.strip_prefix(prefix).is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_')
        }) {
            return (construct, Some(prefix.trim().to_owned()));
        }
    }
    if let Some((target, _)) = line.split_once("<-").or_else(|| line.split_once(":=")) {
        return (
            SourceConstruct::Assignment,
            (!target.trim().is_empty()).then(|| target.trim().to_owned()),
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
            ("SubAlgoritmo Calcular(x)", SourceConstruct::Procedure),
            ("Dimensión datos[3]", SourceConstruct::VariableDeclaration),
            ("ParaCada elemento De datos Hacer", SourceConstruct::Loop),
            ("x := 4", SourceConstruct::Assignment),
            ("Leer dato", SourceConstruct::Input),
        ] {
            assert_eq!(classify_line(line).0, expected, "{line}");
        }
        assert_eq!(classify_line("Retornar x").0, SourceConstruct::Unrecognized);
        assert_eq!(classify_line("repetirAlgo()").0, SourceConstruct::Call);
        assert_eq!(classify_line("silla <- 2").0, SourceConstruct::Assignment);
        assert_eq!(
            classify_line("algoritmoExtra <- 1").0,
            SourceConstruct::Assignment
        );
    }

    #[test]
    fn learning_ignores_comments_and_literal_delimiters_on_later_lines() {
        let source = "Algoritmo Prueba\n\n// Si falso Entonces\nEscribir 'x <- 2 // texto'\nLeer dato\nFinAlgoritmo";
        for (line, expected) in [
            (1, Some(SourceConstruct::Program)),
            (2, None),
            (3, None),
            (4, Some(SourceConstruct::Output)),
            (5, Some(SourceConstruct::Input)),
        ] {
            let SourceLineAnalysisOutcome::Complete { analysis, .. } =
                profile_adapter(source, line, &|| false)
            else {
                panic!("expected completed analysis");
            };
            assert_eq!(analysis.map(|item| item.construct), expected, "line {line}");
        }
        assert_eq!(
            profile_adapter(source, 4, &|| true),
            SourceLineAnalysisOutcome::Cancelled
        );
    }
}
