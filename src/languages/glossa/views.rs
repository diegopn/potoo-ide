pub(crate) fn source_line_code(source: &str, line: usize) -> String {
    line.checked_sub(1)
        .and_then(|index| source.lines().nth(index))
        .map(|line| {
            let mut chars = line.char_indices().peekable();
            let mut quoted = false;
            while let Some((offset, character)) = chars.next() {
                if character == '\'' {
                    if quoted && chars.peek().is_some_and(|(_, next)| *next == '\'') {
                        chars.next();
                    } else {
                        quoted = !quoted;
                    }
                } else if character == '!' && !quoted {
                    return line[..offset].to_owned();
                }
            }
            line.to_owned()
        })
        .unwrap_or_default()
}

pub(crate) fn is_blank_or_line_comment(source: &str, line: usize) -> bool {
    source_line_code(source, line).trim().is_empty()
}

pub(crate) fn without_literals_and_comments(source: &str) -> String {
    let mut result = String::new();
    let mut chars = source.chars().peekable();
    let mut quoted = false;
    let mut comment = false;
    while let Some(character) = chars.next() {
        if character == '\n' {
            quoted = false;
            comment = false;
            result.push('\n');
        } else if comment {
            result.push(' ');
        } else if quoted {
            result.push(' ');
            if character == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    result.push(' ');
                } else {
                    quoted = false;
                }
            }
        } else {
            match character {
                '!' => {
                    comment = true;
                    result.push(' ');
                }
                '\'' => {
                    quoted = true;
                    result.push(' ');
                }
                _ => result.push(character),
            }
        }
    }
    result
}

// Keep the first physical line number so callers can still locate the statement.
pub(super) fn logical_lines(masked: &str) -> Vec<(usize, String)> {
    let mut statements: Vec<(usize, String)> = Vec::new();
    for (index, raw) in masked.lines().enumerate() {
        let raw = raw.trim();
        if let Some(rest) = raw.strip_prefix('&')
            && let Some((_, statement)) = statements.last_mut()
        {
            statement.push(' ');
            statement.push_str(rest.trim());
        } else {
            statements.push((index, raw.to_owned()));
        }
    }
    statements
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_comments_and_escaped_quotes_without_changing_columns() {
        let source = "ΓΡΑΨΕ 'α!β''γ' ! σχόλιο\n! άλλο\n";
        let masked = without_literals_and_comments(source);
        assert_eq!(masked.chars().count(), source.chars().count());
        assert_eq!(masked.lines().next().unwrap().trim(), "ΓΡΑΨΕ");
        assert!(is_blank_or_line_comment(source, 2));
    }
}
