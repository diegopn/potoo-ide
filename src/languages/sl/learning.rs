use crate::languages::model::{
    SourceConstruct, SourceDimension, SourceLineAnalysisOutcome, SourceSymbol,
};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    let mut result = crate::languages::support::basic_learning_adapter(
        source,
        one_based_line,
        is_cancelled,
        super::diagnostics::analyze,
        classify_line,
    );
    if let SourceLineAnalysisOutcome::Complete {
        analysis: Some(analysis),
        ..
    } = &mut result
    {
        for symbol in analysis
            .variables
            .iter_mut()
            .chain(analysis.parameters.iter_mut())
        {
            set_dimensions(symbol);
        }
        if let Some(line) = source.lines().nth(one_based_line.saturating_sub(1))
            && let Some((_, rest)) = line.split_once('(')
            && let Some((parameters, _)) = rest.split_once(')')
        {
            for (symbol, parameter) in analysis.parameters.iter_mut().zip(parameters.split(',')) {
                symbol.by_reference = parameter.trim_start().starts_with("ref ");
            }
        }
    }
    result
}

fn set_dimensions(symbol: &mut SourceSymbol) {
    let text = symbol.type_name.trim();
    if !(text.starts_with("vector ") || text.starts_with("matriz ")) {
        return;
    }
    let Some((_, rest)) = text.split_once('[') else {
        return;
    };
    let Some((shape, _)) = rest.split_once(']') else {
        return;
    };
    let dimensions: Option<Vec<_>> = shape
        .split(',')
        .map(|part| {
            let part = part.trim();
            let upper_bound = if part == "*" {
                None
            } else {
                Some(part.parse::<i64>().ok().filter(|n| *n > 0)?)
            };
            Some(SourceDimension {
                lower_bound: Some(1),
                upper_bound,
            })
        })
        .collect();
    if let Some(bounds) = dimensions {
        symbol.dimensions = bounds;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sl_learning_preserves_array_bounds_and_reference_parameters() {
        let source = "programa exemplo\nvar\nvalues: vector [3] numerico\nopen: vector [*] numerico\ninicio\nfin\nsubrutina change(ref item: numerico)\ninicio\nitem = 1\nfin";
        for (line, upper) in [(3, Some(3)), (4, None)] {
            let SourceLineAnalysisOutcome::Complete {
                analysis: Some(analysis),
                ..
            } = profile_adapter(source, line, &|| false)
            else {
                panic!("missing declaration")
            };
            assert_eq!(
                analysis.variables[0].dimensions,
                vec![SourceDimension {
                    lower_bound: Some(1),
                    upper_bound: upper
                }]
            );
        }
        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(analysis),
            ..
        } = profile_adapter(source, 7, &|| false)
        else {
            panic!("missing routine")
        };
        assert!(analysis.parameters[0].by_reference);
    }
}
