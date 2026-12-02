use std::ops::Range;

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
