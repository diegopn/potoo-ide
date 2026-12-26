use super::*;

pub(super) fn constant_condition_problem(
    line: &str,
    line_number: usize,
    language: Language,
) -> Option<LearningProblem> {
    let condition = extract_condition(line, language);
    let normalized = condition.to_lowercase();
    let syntax = &language.profile().teaching.syntax;
    let always_true = syntax.true_literals.contains(&normalized.as_str());
    if !always_true && !syntax.false_literals.contains(&normalized.as_str()) {
        return None;
    }
    Some(LearningProblem {
        kind: LearningProblemKind::PossibleLogic,
        severity: LearningSeverity::Warning,
        line: line_number,
        column: character_column(line, &condition),
        text: LearningProblemText::ConstantCondition { always_true },
        message: if always_true {
            "A condição é sempre verdadeira; o ramo alternativo pode nunca ser executado."
                .to_owned()
        } else {
            "A condição é sempre falsa; o bloco pode nunca ser executado.".to_owned()
        },
        suggestion: Some("Confira se a condição deveria comparar uma variável.".to_owned()),
    })
}

pub(super) fn constant_index_problems(
    source: &str,
    selected_statement: &str,
    line_number: usize,
    statement_column: usize,
    language: Language,
    is_cancelled: &impl Fn() -> bool,
) -> Option<Vec<LearningProblem>> {
    // No indexed expression can occur without an opening bracket in the statement.
    // Avoid masking and scanning the entire document for ordinary statements.
    if !selected_statement.contains('[') {
        return Some(Vec::new());
    }
    let source_code = (language.profile().without_literals_and_comments)(source);
    let arrays = declared_array_bounds(source, &source_code, language, is_cancelled)?;
    let code = (language.profile().without_literals_and_comments)(selected_statement);
    let characters = code.chars().collect::<Vec<_>>();
    let positions = statement_positions(&characters, line_number, statement_column, language);
    let mut problems = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        if is_cancelled() {
            return None;
        }
        skip_spaces(&characters, &mut index);
        let name_start = index;
        let Some(name) = read_identifier(&characters, &mut index) else {
            index += 1;
            continue;
        };
        let array_name = if language.profile().case_sensitive_identifiers {
            name.clone()
        } else {
            name.to_lowercase()
        };
        let Some(dimensions) = arrays.get(&array_name) else {
            continue;
        };
        skip_spaces(&characters, &mut index);
        let mut dimension_index = 0;
        while characters.get(index) == Some(&'[') {
            // A multidimensional index can use separate brackets or a
            // comma-separated group. Only inspect groups of literal integers.
            let mut next = index + 1;
            let mut values = Vec::new();
            let closed = loop {
                skip_spaces(&characters, &mut next);
                let Some(value) = read_integer(&characters, &mut next) else {
                    break false;
                };
                values.push(value);
                if values.len() > dimensions.len().saturating_sub(dimension_index) {
                    break false;
                }
                skip_spaces(&characters, &mut next);
                match characters.get(next) {
                    Some(']') => {
                        next += 1;
                        break true;
                    }
                    Some(',') => next += 1,
                    _ => break false,
                }
            };
            if !closed {
                break;
            }
            index = next;
            for value in values {
                if let Some(dimension) = dimensions.get(dimension_index)
                    && let (Some(lower), Some(upper)) =
                        (dimension.lower_bound, dimension.upper_bound)
                    && !(lower..=upper).contains(&value)
                {
                    problems.push(LearningProblem {
                        kind: LearningProblemKind::Logic,
                        severity: LearningSeverity::Error,
                        line: positions
                            .get(name_start)
                            .map_or(line_number, |(line, _)| *line),
                        column: positions
                            .get(name_start)
                            .map_or(statement_column + name_start, |(_, column)| *column),
                        text: LearningProblemText::ConstantIndex {
                            index: value,
                            name: name.clone(),
                            lower_bound: lower,
                            upper_bound: upper,
                        },
                        message: format!(
                            "O índice {value} está fora dos limites de `{name}` ({lower} a {upper})."
                        ),
                        suggestion: Some(format!(
                            "Use um índice entre {lower} e {upper} em `{name}`."
                        )),
                    });
                }
                dimension_index += 1;
            }
            skip_spaces(&characters, &mut index);
        }
    }
    Some(problems)
}

fn statement_positions(
    characters: &[char],
    first_line: usize,
    first_column: usize,
    language: Language,
) -> Vec<(usize, usize)> {
    let universal_line_endings = language.profile().lexer.line_endings
        == crate::features::source::LineEndingPolicy::Universal;
    let mut positions = Vec::with_capacity(characters.len());
    let (mut line, mut column) = (first_line, first_column);
    let mut previous_was_carriage_return = false;

    for character in characters {
        positions.push((line, column));
        match character {
            '\r' if universal_line_endings => {
                line += 1;
                column = 1;
                previous_was_carriage_return = true;
            }
            '\n' => {
                if !(universal_line_endings && previous_was_carriage_return) {
                    line += 1;
                }
                column = 1;
                previous_was_carriage_return = false;
            }
            _ => {
                column += 1;
                previous_was_carriage_return = false;
            }
        }
    }
    positions
}

fn declared_array_bounds(
    source: &str,
    masked_source: &str,
    language: Language,
    is_cancelled: &impl Fn() -> bool,
) -> Option<HashMap<String, Vec<SourceDimension>>> {
    match language.profile().declared_array_bounds {
        Some(adapter) => adapter(source, masked_source, is_cancelled),
        None => Some(HashMap::new()),
    }
}

fn character_column(line: &str, fragment: &str) -> usize {
    line.find(fragment)
        .map(|byte_offset| line[..byte_offset].chars().count() + 1)
        .unwrap_or(1)
}

pub(super) fn extract_condition(line: &str, language: Language) -> String {
    let syntax = &language.profile().teaching.syntax;
    let mut condition = line.trim();
    let lowercase = condition.to_lowercase();
    if let Some(keyword) = syntax
        .condition_starts
        .iter()
        .find(|keyword| lowercase.starts_with(**keyword))
    {
        condition = condition[keyword.len()..].trim();
    }
    if let Some(end) = syntax
        .condition_ends
        .iter()
        .find_map(|ending| condition.to_lowercase().find(ending))
    {
        condition = condition[..end].trim();
    }
    condition
        .trim_end_matches(['{', ';'])
        .trim()
        .trim_matches(['(', ')', ' '])
        .to_owned()
}

pub(super) fn suggest_condition_change(condition: &str) -> Option<String> {
    let mut index = 0;
    let mut quote: Option<char> = None;
    while index < condition.len() {
        let character = condition[index..].chars().next()?;
        let next_index = index + character.len_utf8();

        if let Some(active_quote) = quote {
            if character == '\\' {
                index = condition[next_index..]
                    .chars()
                    .next()
                    .map_or(next_index, |escaped| next_index + escaped.len_utf8());
            } else {
                if character == active_quote {
                    quote = None;
                }
                index = next_index;
            }
            continue;
        }

        if matches!(character, '\'' | '"') {
            quote = Some(character);
            index = next_index;
            continue;
        }
        if character == '#'
            || condition[index..].starts_with("//")
            || condition[index..].starts_with("/*")
        {
            break;
        }
        if !character.is_ascii_digit() {
            index = next_index;
            continue;
        }

        let end = condition[index..]
            .find(|next: char| !next.is_ascii_digit())
            .map_or(condition.len(), |offset| index + offset);
        let previous = condition[..index].chars().next_back();
        let next = condition[end..].chars().next();
        let is_exponent_continuation = matches!(previous, Some('+' | '-'))
            && condition[..index]
                .chars()
                .rev()
                .nth(1)
                .is_some_and(|character| matches!(character, 'e' | 'E'));
        let is_identifier_continuation = previous.is_some_and(is_identifier_character)
            || next.is_some_and(is_identifier_character)
            || is_exponent_continuation;

        if !is_identifier_continuation && let Ok(number) = condition[index..end].parse::<i64>() {
            let replacement = if number > 2 {
                number.saturating_sub(2)
            } else {
                number.saturating_add(2)
            }
            .to_string();
            return Some(format!(
                "{}{}{}",
                &condition[..index],
                replacement,
                &condition[end..]
            ));
        }
        index = end;
    }
    None
}

fn is_identifier_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

#[cfg(test)]
mod condition_suggestion_tests {
    use super::suggest_condition_change;

    #[test]
    fn does_not_change_digits_in_identifiers_strings_or_comments() {
        assert_eq!(
            suggest_condition_change("nota1 > 0"),
            Some("nota1 > 2".to_owned())
        );
        assert_eq!(suggest_condition_change("texto == \"nota1\""), None);
        assert_eq!(suggest_condition_change("texto == palavra // nota1"), None);
    }
}

#[cfg(test)]
mod constant_index_location_tests {
    use super::{LearningProblemText, constant_index_problems};
    use crate::languages::model::Language;

    #[test]
    fn constant_index_location_tracks_lf_only_and_universal_line_endings() {
        let calango = constant_index_problems(
            "algoritmo dados;\nprincipal\ninteiro dados[3];\nfimPrincipal",
            "escreva(\r\n dados[3]\r\n)",
            4,
            2,
            Language::Calango,
            &|| false,
        )
        .expect("the analysis is not cancelled");
        assert_eq!((calango[0].line, calango[0].column), (5, 2));

        let visualg = constant_index_problems(
            "dados: vetor[1..3] de inteiro",
            "escreva(\r\n  dados[0]\r\n)",
            4,
            1,
            Language::Visualg,
            &|| false,
        )
        .expect("the analysis is not cancelled");
        assert_eq!((visualg[0].line, visualg[0].column), (5, 3));
    }

    #[test]
    fn multidimensional_constant_indices_check_each_declared_bound() {
        let source = "dados: vetor[1..3, 2..4] de inteiro";
        let problems = constant_index_problems(
            source,
            "escreva(dados[0, 5])",
            7,
            1,
            Language::Visualg,
            &|| false,
        )
        .unwrap();
        assert_eq!(problems.len(), 2);
        assert!(matches!(
            problems[0].text,
            LearningProblemText::ConstantIndex {
                index: 0,
                lower_bound: 1,
                upper_bound: 3,
                ..
            }
        ));
        assert!(matches!(
            problems[1].text,
            LearningProblemText::ConstantIndex {
                index: 5,
                lower_bound: 2,
                upper_bound: 4,
                ..
            }
        ));
        let dynamic = constant_index_problems(
            source,
            "escreva(dados[0, i + 1])",
            7,
            1,
            Language::Visualg,
            &|| false,
        )
        .unwrap();
        assert!(dynamic.is_empty());
    }
}
