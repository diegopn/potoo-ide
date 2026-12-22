use super::model::{LearningSymbol, LearningTopic};
use crate::languages::model::{Language, SourceCall};

pub(crate) fn assignment_operator(language: Language) -> &'static str {
    match language {
        Language::Portugol | Language::Calango => "=",
        Language::Visualg | Language::Mapler | Language::PseInt => "<-",
        Language::Glossa => "<-",
        Language::ApCsp | Language::Cambridge | Language::Lse => "←",
        Language::AlgoBox => " PREND_LA_VALEUR ",
        Language::Sl => "=",
        Language::Potigol | Language::GPortugol => ":=",
    }
}

pub(super) fn expression_for_line(
    line: &str,
    topic: LearningTopic,
    language: Language,
    command: Option<&str>,
    call: Option<&SourceCall>,
) -> Option<String> {
    match topic {
        LearningTopic::Output => output_expression(line, language, command, call),
        LearningTopic::Assignment => assignment_expression(line, language),
        LearningTopic::Return => return_expression(line, language),
        LearningTopic::Program => nonempty(line),
        _ => None,
    }
}

pub(super) fn input_target(
    line: &str,
    language: Language,
    call: Option<&SourceCall>,
    variables: &[LearningSymbol],
    command: Option<&str>,
) -> Option<String> {
    call.and_then(|call| nonempty_list(&call.arguments))
        .or_else(|| {
            nonempty_list(
                &variables
                    .iter()
                    .map(|variable| variable.name.clone())
                    .collect::<Vec<_>>(),
            )
        })
        .or_else(|| assignment_target(line, language))
        .or_else(|| command.and_then(|command| instruction_payload(line, command)))
}

pub(super) fn loop_condition(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let lowercase = trimmed.to_lowercase();
    let mut condition = if let Some(rest) =
        ["enquanto", "mientras", "while"]
            .iter()
            .find_map(|keyword| {
                lowercase
                    .starts_with(keyword)
                    .then(|| trimmed[keyword.len()..].trim_start())
            }) {
        rest
    } else if ["repetir", "repeat"]
        .iter()
        .any(|keyword| lowercase.starts_with(keyword))
    {
        let marker = lowercase
            .find("hasta")
            .map(|offset| offset + "hasta".len())
            .or_else(|| lowercase.find("until").map(|offset| offset + "until".len()))?;
        trimmed[marker..].trim_start()
    } else {
        return None;
    };
    let lowercase = condition.to_lowercase();
    let boundary = [" faça", " faca", " hacer", " do", " {"]
        .iter()
        .filter_map(|marker| lowercase.find(marker))
        .min();
    if let Some(boundary) = boundary {
        condition = condition[..boundary].trim_end();
    }
    condition = condition.trim_end_matches(['{', ';']).trim();
    if condition.starts_with('(') && condition.ends_with(')') {
        condition = &condition[1..condition.len() - 1];
    }
    nonempty(condition)
}

fn output_expression(
    line: &str,
    language: Language,
    command: Option<&str>,
    call: Option<&SourceCall>,
) -> Option<String> {
    if matches!(
        language,
        Language::Glossa | Language::Cambridge | Language::AlgoBox | Language::Lse
    ) {
        let (_, payload) = line.trim().split_once(char::is_whitespace)?;
        return nonempty(trim_statement_end(payload)?);
    }
    command
        .and_then(|command| instruction_payload(line, command))
        .or_else(|| call.and_then(|call| nonempty_list(&call.arguments)))
}

fn assignment_expression(line: &str, language: Language) -> Option<String> {
    let (_, expression) = split_assignment(line, language)?;
    nonempty(trim_statement_end(expression)?)
}

fn assignment_target(line: &str, language: Language) -> Option<String> {
    let (target, _) = split_assignment(line, language)?;
    let target = target.trim();
    let target = target
        .strip_prefix("var ")
        .or_else(|| target.strip_prefix("var\t"))
        .unwrap_or(target)
        .trim();
    nonempty(target)
}

fn split_assignment(line: &str, language: Language) -> Option<(&str, &str)> {
    if language == Language::AlgoBox {
        let operator = " PREND_LA_VALEUR ";
        let position = line.to_ascii_uppercase().find(operator)?;
        return Some((&line[..position], &line[position + operator.len()..]));
    }
    if matches!(
        language,
        Language::Glossa | Language::Cambridge | Language::Lse
    ) {
        return line
            .split_once('←')
            .or_else(|| line.split_once("<-"))
            .or_else(|| {
                (language == Language::Lse)
                    .then(|| line.split_once('_'))
                    .flatten()
            });
    }
    line.split_once(assignment_operator(language))
}

fn return_expression(line: &str, language: Language) -> Option<String> {
    let trimmed = line.trim();
    if matches!(
        language,
        Language::Glossa | Language::Cambridge | Language::AlgoBox | Language::Lse
    ) {
        return trimmed
            .split_once(char::is_whitespace)
            .and_then(|(_, rest)| trim_statement_end(rest))
            .and_then(nonempty);
    }
    let lowercase = trimmed.to_lowercase();
    ["retorne", "retorna", "return"]
        .iter()
        .find_map(|keyword| {
            lowercase
                .starts_with(keyword)
                .then(|| trimmed[keyword.len()..].trim_start())
        })
        .and_then(trim_statement_end)
        .and_then(nonempty)
}

fn profile_clause(line: &str, endings: &[&str]) -> String {
    let line = line.trim();
    let Some((_, rest)) = line.split_once(char::is_whitespace) else {
        return String::new();
    };
    let rest = rest.trim();
    let mut end = rest.len();
    let mut offset = 0;
    for word in rest.split_inclusive(char::is_whitespace) {
        if endings
            .iter()
            .any(|ending| word.trim().to_uppercase() == *ending)
        {
            end = offset;
            break;
        }
        offset += word.len();
    }
    let value = rest[..end].trim().trim_end_matches([';', '{']).trim();
    value
        .strip_prefix('(')
        .and_then(|value| value.strip_suffix(')'))
        .unwrap_or(value)
        .trim()
        .to_owned()
}

// Match Greek keywords as tokens, including when punctuation follows them.
fn glossa_clause(line: &str, endings: &[&str]) -> String {
    let line = line.trim();
    let first = crate::languages::glossa::completion::identifier_at_start(line);
    let rest = line[first.len()..].trim();
    let masked = crate::languages::glossa::views::without_literals_and_comments(rest);
    let chars: Vec<char> = masked.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index].is_alphanumeric() || chars[index] == '_' {
            let start = index;
            while index < chars.len()
                && (chars[index].is_alphanumeric()
                    || chars[index] == '_'
                    || matches!(chars[index] as u32, 0x0300..=0x036f))
            {
                index += 1;
            }
            let word: String = chars[start..index].iter().collect();
            if endings.contains(&word.to_uppercase().as_str()) {
                let value = rest.chars().take(start).collect::<String>();
                let value = value.trim();
                let masked = crate::languages::glossa::views::without_literals_and_comments(value);
                let mut depth = 0usize;
                let mut outer_end = None;
                if masked.starts_with('(') {
                    for (i, c) in masked.chars().enumerate() {
                        match c {
                            '(' => depth += 1,
                            ')' => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    outer_end = Some(i);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if outer_end.is_some_and(|i| i + 1 == masked.chars().count()) {
                    return value
                        .strip_prefix('(')
                        .and_then(|v| v.strip_suffix(')'))
                        .unwrap_or(value)
                        .trim()
                        .to_owned();
                }
                return value.to_owned();
            }
        } else {
            index += 1;
        }
    }
    rest.to_owned()
}

pub(super) fn profile_condition(line: &str, language: Language) -> String {
    if language == Language::Glossa {
        return glossa_clause(line, &["ΤΟΤΕ"]);
    }
    let endings: &[&str] = match language {
        Language::Glossa => &["ΤΟΤΕ"],
        Language::Cambridge => &["THEN", "OF"],
        Language::AlgoBox | Language::Lse => &["ALORS"],
        _ => return super::problems::extract_condition(line),
    };
    if language == Language::Cambridge
        && line
            .trim_start()
            .to_ascii_uppercase()
            .starts_with("CASE OF ")
    {
        return line.trim_start()[8..].trim().to_owned();
    }
    profile_clause(line, endings)
}

pub(super) fn profile_loop_condition(line: &str, language: Language) -> Option<String> {
    if language == Language::Glossa {
        let keyword =
            crate::languages::glossa::completion::identifier_at_start(line).to_uppercase();
        return match keyword.as_str() {
            "ΟΣΟ" => nonempty(&glossa_clause(line, &["ΕΠΑΝΑΛΑΒΕ"])),
            "ΜΕΧΡΙΣ_ΟΤΟΥ" => nonempty(&glossa_clause(line, &[])),
            "ΓΙΑ" => nonempty(&glossa_clause(line, &["ΕΠΑΝΑΛΑΒΕ"])),
            _ => None,
        };
    }
    let keyword = line.split_whitespace().next()?.to_uppercase();
    match (language, keyword.as_str()) {
        (Language::Glossa, "ΟΣΟ") => nonempty(&profile_clause(line, &["ΕΠΑΝΑΛΑΒΕ"])),
        (Language::Cambridge, "WHILE") | (Language::AlgoBox, "TANT_QUE") => {
            nonempty(&profile_clause(line, &["FAIRE"]))
        }
        _ => None,
    }
}

fn instruction_payload(line: &str, command: &str) -> Option<String> {
    let trimmed = line.trim();
    let command_end = command.len();
    if !trimmed
        .get(..command_end)
        .is_some_and(|prefix| prefix.to_uppercase() == command.to_uppercase())
    {
        return None;
    }
    let mut payload = trim_statement_end(&trimmed[command_end..])?;
    if payload.starts_with('(') && payload.ends_with(')') {
        payload = &payload[1..payload.len() - 1];
    }
    nonempty(payload)
}

fn nonempty_list(values: &[String]) -> Option<String> {
    let values = values
        .iter()
        .map(String::as_str)
        .filter(|value| !value.trim().is_empty())
        .collect::<Vec<_>>();
    (!values.is_empty()).then(|| values.join(", "))
}

fn trim_statement_end(value: &str) -> Option<&str> {
    let value = value.trim();
    Some(value.trim_end_matches([';', '.']).trim_end())
}

fn nonempty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}
