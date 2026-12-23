use std::ops::Range;

use crate::languages::model::{
    SourceConstruct, SourceDimension, SourceLineAnalysis, SourceLineAnalysisOutcome, SourceSymbol,
};

use crate::features::source::{LexerConfig, LineCommentTerminator, LineEndingPolicy, QuoteRule};

pub(crate) const DOUBLE_QUOTE: QuoteRule = QuoteRule {
    delimiter: '"',
    escape: Some('\\'),
    doubled_delimiter: false,
    allows_newlines: true,
    allows_escaped_newlines: true,
    allows_carriage_returns: true,
};

pub(crate) const SINGLE_QUOTE: QuoteRule = QuoteRule {
    delimiter: '\'',
    doubled_delimiter: true,
    ..DOUBLE_QUOTE
};

pub(crate) const SLASH_LEXER: LexerConfig<'static> = LexerConfig {
    line_comments: &["//"],
    line_comment_filter: None,
    line_comment_terminator: LineCommentTerminator::AnyNewline,
    line_endings: LineEndingPolicy::Universal,
    bare_cr_advances_line_without_separator: false,
    interpolated_strings: false,
    block_comments: &[("/*", "*/")],
    quote_rules: &[DOUBLE_QUOTE],
    hyphenated_words: &[],
    ignore_leading_bom: true,
};

pub(crate) fn source_line_code(source: &str, one_based_line: usize) -> String {
    source
        .lines()
        .nth(one_based_line.saturating_sub(1))
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn source_statement_range(
    _source: &str,
    _one_based_line: usize,
    _one_based_column: usize,
) -> Option<Range<usize>> {
    None
}

pub(crate) fn is_blank_or_line_comment(source: &str, one_based_line: usize) -> bool {
    let line = source
        .lines()
        .nth(one_based_line.saturating_sub(1))
        .unwrap_or_default()
        .trim();
    line.is_empty() || line.starts_with("//") || line.starts_with('#')
}

pub(crate) fn without_literals_and_comments(source: &str) -> String {
    let characters = source.chars().collect::<Vec<_>>();
    let mut masked = Vec::with_capacity(characters.len());
    let mut index = 0;

    while index < characters.len() {
        let current = characters[index];
        let next = characters.get(index + 1).copied();
        if matches!(current, '"' | '\'') {
            let quote = current;
            masked.push(' ');
            index += 1;
            while index < characters.len() {
                let current = characters[index];
                masked.push(if current == '\n' { '\n' } else { ' ' });
                index += 1;
                if current == '\\' && index < characters.len() {
                    let escaped = characters[index];
                    masked.push(if escaped == '\n' { '\n' } else { ' ' });
                    index += 1;
                } else if current == quote {
                    break;
                }
            }
            continue;
        }

        if current == '/' && matches!(next, Some('/') | Some('*')) {
            let block = next == Some('*');
            masked.extend([' ', ' ']);
            index += 2;
            while index < characters.len() {
                if block && characters[index] == '*' && characters.get(index + 1) == Some(&'/') {
                    masked.extend([' ', ' ']);
                    index += 2;
                    break;
                }
                let current = characters[index];
                if !block && current == '\n' {
                    masked.push('\n');
                    index += 1;
                    break;
                }
                masked.push(if current == '\n' { '\n' } else { ' ' });
                index += 1;
            }
            continue;
        }

        if current == '#' {
            while index < characters.len() && characters[index] != '\n' {
                masked.push(' ');
                index += 1;
            }
            continue;
        }

        masked.push(current);
        index += 1;
    }

    masked.into_iter().collect()
}

pub(crate) fn basic_learning_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
    diagnostics: fn(&str) -> Vec<crate::languages::model::SourceDiagnostic>,
    classify: fn(&str) -> (SourceConstruct, Option<String>),
) -> SourceLineAnalysisOutcome {
    use crate::languages::model::SourceDiagnosticKind;

    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let diagnostics = diagnostics(source);
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let line = source_line_code(source, one_based_line);
    let line_count = source.lines().count();
    let analysis = if one_based_line == 0
        || one_based_line > line_count
        || diagnostics.iter().any(|diagnostic| {
            diagnostic.line == one_based_line
                && diagnostic.kind != SourceDiagnosticKind::StaticAnalysis
        }) {
        None
    } else {
        let code = without_literals_and_comments(&line);
        let (construct, classified_name) = classify(&code);
        let (name, parameters) = if matches!(
            construct,
            SourceConstruct::Function | SourceConstruct::Procedure
        ) {
            routine_details(&code)
                .map(|(name, parameters)| (Some(name), parameters))
                .unwrap_or((classified_name, Vec::new()))
        } else {
            (classified_name, Vec::new())
        };
        let variables = if construct == SourceConstruct::VariableDeclaration {
            declaration_symbols(&code)
        } else {
            Vec::new()
        };
        (construct != SourceConstruct::Unrecognized).then(|| SourceLineAnalysis {
            line: one_based_line,
            column: line
                .chars()
                .take_while(|character| character.is_whitespace())
                .count()
                + 1,
            construct,
            name,
            return_type: None,
            parameters,
            variables,
            call: None,
        })
    };
    SourceLineAnalysisOutcome::Complete {
        analysis,
        diagnostics,
    }
}

fn routine_details(line: &str) -> Option<(String, Vec<SourceSymbol>)> {
    let trimmed = line.trim();
    let lowercase = trimmed.to_lowercase();
    let keyword = [
        "funcion",
        "function",
        "subproceso",
        "subrutina",
        "procedimiento",
        "procedure",
    ]
    .into_iter()
    .find(|keyword| {
        lowercase.starts_with(keyword)
            && trimmed
                .get(keyword.len()..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_whitespace)
    })?;
    let declaration = trimmed.get(keyword.len()..)?.trim();
    let parameters_start = declaration.find('(');
    let name_source = parameters_start
        .map(|start| &declaration[..start])
        .unwrap_or(declaration)
        .trim();
    let name = name_source.split_whitespace().last()?.to_owned();
    let parameters = parameters_start
        .and_then(|start| declaration[start + 1..].find(')').map(|end| (start, end)))
        .map(|(start, end)| {
            declaration[start + 1..start + 1 + end]
                .split(',')
                .filter_map(parameter_symbol)
                .collect()
        })
        .unwrap_or_default();
    Some((name, parameters))
}

fn parameter_symbol(source: &str) -> Option<SourceSymbol> {
    let parameter = source.trim();
    if parameter.is_empty() {
        return None;
    }
    let (name, type_name) = parameter
        .split_once(':')
        .map_or((parameter, "?"), |(name, type_name)| {
            (name.trim(), type_name.trim())
        });
    let name = name.split_whitespace().last()?.trim_start_matches('&');
    (!name.is_empty()).then(|| SourceSymbol {
        name: name.to_owned(),
        type_name: type_name.to_owned(),
        is_constant: false,
        by_reference: parameter.trim_start().starts_with('&'),
        dimensions: Vec::new(),
        initializer: None,
    })
}

fn declaration_symbols(line: &str) -> Vec<SourceSymbol> {
    let trimmed = line.trim();
    let lowercase = trimmed.to_lowercase();
    if lowercase.starts_with("dimension ") {
        return dimension_symbols(trimmed["dimension".len()..].trim());
    }
    let declaration = if lowercase.starts_with("definir ") {
        let rest = trimmed.get("definir".len()..).unwrap_or_default().trim();
        let lower_rest = rest.to_lowercase();
        lower_rest
            .find(" como ")
            .map(|offset| (&rest[..offset], &rest[offset + " como ".len()..]))
    } else {
        trimmed.split_once(':')
    };
    let Some((names, type_name)) = declaration else {
        return Vec::new();
    };
    let type_name = match type_name.trim().to_lowercase().as_str() {
        "entero" | "enteros" | "integer" => "inteiro".to_owned(),
        _ => type_name.trim().to_owned(),
    };
    names
        .split(',')
        .filter_map(|name| {
            let name = name.trim();
            let mut characters = name.chars();
            let first = characters.next()?;
            (first.is_alphabetic() || first == '_')
                .then(|| {
                    characters.all(|character| character.is_alphanumeric() || character == '_')
                })
                .filter(|valid| *valid)
                .map(|_| SourceSymbol {
                    name: name.to_owned(),
                    type_name: type_name.clone(),
                    is_constant: false,
                    by_reference: false,
                    dimensions: Vec::new(),
                    initializer: None,
                })
        })
        .collect()
}

fn dimension_symbols(declarations: &str) -> Vec<SourceSymbol> {
    let mut symbols = Vec::new();
    let mut start = 0;
    let mut bracket_depth = 0usize;
    for (offset, character) in declarations.char_indices() {
        match character {
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            ',' if bracket_depth == 0 => {
                if let Some(symbol) = dimension_symbol(&declarations[start..offset]) {
                    symbols.push(symbol);
                }
                start = offset + character.len_utf8();
            }
            _ => {}
        }
    }
    if let Some(symbol) = dimension_symbol(&declarations[start..]) {
        symbols.push(symbol);
    }
    symbols
}

fn dimension_symbol(declaration: &str) -> Option<SourceSymbol> {
    let declaration = declaration.trim().trim_end_matches(';').trim();
    let (name, dimensions) = declaration.split_once('[')?;
    let name = name.trim();
    let mut characters = name.chars();
    let first = characters.next()?;
    if !first.is_alphabetic() && first != '_' {
        return None;
    }
    if !characters.all(|character| character.is_alphanumeric() || character == '_') {
        return None;
    }
    let dimensions = dimensions.split_once(']')?.0;
    let dimensions = dimensions
        .split(',')
        .map(|dimension| SourceDimension {
            lower_bound: Some(1),
            upper_bound: dimension.trim().parse().ok(),
        })
        .collect();
    Some(SourceSymbol {
        name: name.to_owned(),
        type_name: "não especificado".to_owned(),
        is_constant: false,
        by_reference: false,
        dimensions,
        initializer: None,
    })
}

#[cfg(test)]
mod tests {
    use super::routine_details;

    #[test]
    fn extracts_routine_names_and_parameters_without_guessing_unknown_types() {
        let (name, parameters) = routine_details("Funcion resultado <- Factorial(numero)")
            .expect("routine name should be found");

        assert_eq!(name, "Factorial");
        assert_eq!(parameters.len(), 1);
        assert_eq!(parameters[0].name, "numero");
        assert_eq!(parameters[0].type_name, "?");

        let (name, parameters) = routine_details("PROCEDURE média(valor: real, ativo)")
            .expect("procedure name should be found");
        assert_eq!(name, "média");
        assert_eq!(parameters.len(), 2);
        assert_eq!(parameters[0].type_name, "real");
        assert_eq!(parameters[1].name, "ativo");
    }
}
