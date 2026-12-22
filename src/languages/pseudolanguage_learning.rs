use crate::languages::model::{Language, SourceConstruct, SourceLineAnalysisOutcome, SourceSymbol};

fn symbol(name: &str, type_name: &str) -> Option<SourceSymbol> {
    let name = name.trim();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    Some(SourceSymbol {
        name: name.to_owned(),
        type_name: if type_name.trim().is_empty() {
            "?".to_owned()
        } else {
            type_name.trim().trim_end_matches(':').to_owned()
        },
        is_constant: false,
        by_reference: false,
        dimensions: Vec::new(),
        initializer: None,
    })
}

pub(crate) fn enrich(
    outcome: SourceLineAnalysisOutcome,
    source: &str,
    line: usize,
    language: Language,
) -> SourceLineAnalysisOutcome {
    let SourceLineAnalysisOutcome::Complete {
        mut analysis,
        diagnostics,
    } = outcome
    else {
        return outcome;
    };
    if let Some(analysis) = analysis.as_mut() {
        let raw = source
            .lines()
            .nth(line.saturating_sub(1))
            .unwrap_or_default()
            .trim();
        let body = if language == Language::Lse {
            raw.trim_start_matches('?')
                .trim_start()
                .split_once(char::is_whitespace)
                .map_or("", |(_, body)| body.trim())
        } else {
            raw
        };
        let upper = body.to_ascii_uppercase();
        if analysis.construct == SourceConstruct::VariableDeclaration {
            let symbols = match language {
                Language::Glossa => body.split_once(':').map(|(kind, names)| {
                    names
                        .split(',')
                        .filter_map(|name| symbol(name, kind))
                        .collect::<Vec<_>>()
                }),
                Language::Cambridge => {
                    body.split_once(char::is_whitespace)
                        .and_then(|(keyword, rest)| {
                            if keyword.eq_ignore_ascii_case("CONSTANT") {
                                let (name, value) = rest.split_once('=')?;
                                let mut value_symbol = symbol(name, "")?;
                                value_symbol.is_constant = true;
                                value_symbol.initializer = Some(value.trim().to_owned());
                                Some(vec![value_symbol])
                            } else {
                                let (name, kind) = rest.split_once(':')?;
                                symbol(name, kind).map(|value| vec![value])
                            }
                        })
                }
                Language::AlgoBox => upper.find(" EST_DU_TYPE ").and_then(|offset| {
                    let (name, kind) = body.split_at(offset);
                    symbol(name, kind[" EST_DU_TYPE ".len()..].trim()).map(|value| vec![value])
                }),
                Language::Lse => body
                    .split_once(char::is_whitespace)
                    .and_then(|(kind, name)| symbol(name, kind).map(|value| vec![value])),
                _ => None,
            };
            if let Some(symbols) = symbols {
                analysis.variables = symbols;
            } else {
                analysis.variables.clear();
            }
        }
        if matches!(
            language,
            Language::Glossa | Language::AlgoBox | Language::Lse
        ) && matches!(
            analysis.construct,
            SourceConstruct::Function | SourceConstruct::Procedure
        ) {
            if let Some((head, tail)) = body.split_once('(') {
                analysis.name = head.split_whitespace().last().map(str::to_owned);
                if let Some((parameters, suffix)) = tail.split_once(')') {
                    analysis.parameters = parameters
                        .split(',')
                        .filter_map(|name| {
                            let name = name.trim();
                            let mut value = symbol(name, "?")?;
                            if language == Language::Lse {
                                value.by_reference = !suffix
                                    .split_whitespace()
                                    .skip_while(|word| !word.eq_ignore_ascii_case("LOCAL"))
                                    .skip(1)
                                    .flat_map(|word| word.split(','))
                                    .any(|word| word.trim().eq_ignore_ascii_case(name));
                            }
                            Some(value)
                        })
                        .collect();
                    if language == Language::Glossa {
                        analysis.return_type = suffix
                            .trim()
                            .strip_prefix(':')
                            .map(str::trim)
                            .map(str::to_owned);
                    }
                }
            }
        }
        if language == Language::Cambridge
            && matches!(
                analysis.construct,
                SourceConstruct::Function | SourceConstruct::Procedure
            )
        {
            if let Some((head, tail)) = body.split_once('(') {
                analysis.name = head.split_whitespace().last().map(str::to_owned);
                if let Some((parameters, suffix)) = tail.split_once(')') {
                    analysis.parameters = parameters
                        .split(',')
                        .filter_map(|parameter| {
                            let (name, kind) = parameter.trim().split_once(':')?;
                            let by_reference =
                                name.trim().to_ascii_uppercase().starts_with("BYREF ");
                            let name = name.split_whitespace().last()?;
                            let mut value = symbol(name, kind)?;
                            value.by_reference = by_reference;
                            Some(value)
                        })
                        .collect();
                    if let Some((keyword, kind)) = suffix.trim().split_once(' ')
                        && keyword.eq_ignore_ascii_case("RETURNS")
                    {
                        analysis.return_type = Some(kind.trim().to_owned());
                    }
                }
            }
        }
    }
    SourceLineAnalysisOutcome::Complete {
        analysis,
        diagnostics,
    }
}
