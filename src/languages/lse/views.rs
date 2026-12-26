pub(crate) fn source_line_code(source: &str, line: usize) -> String {
    line.checked_sub(1)
        .and_then(|index| source.lines().nth(index))
        .filter(|text| !is_comment(text))
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn starts_comment(source: &str, offset: usize) -> bool {
    source[..offset]
        .chars()
        .rev()
        .take_while(|c| !matches!(c, '\n' | '\r'))
        .all(|c| c.is_ascii_digit() || c.is_whitespace() || c == '?' || c == '\u{feff}')
}

pub(super) fn statement(line: &str) -> Option<&str> {
    let line = line.trim().trim_start_matches('?').trim_start();
    let (label, body) = line.split_once(char::is_whitespace)?;
    label.parse::<u32>().ok()?;
    let body = body.trim();
    (!body.starts_with('*')).then_some(body)
}

fn is_comment(line: &str) -> bool {
    let text = line.trim_start();
    if text.starts_with('*') {
        return true;
    }
    let text = text.strip_prefix('?').unwrap_or(text).trim_start();
    let prefix = text.split('*').next().unwrap_or_default();
    prefix.len() < text.len() && prefix.trim().parse::<i64>().is_ok()
}

pub(crate) fn is_blank_or_line_comment(source: &str, line: usize) -> bool {
    source_line_code(source, line).trim().is_empty()
}

pub(crate) fn without_literals_and_comments(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    for (index, line) in source.split('\n').enumerate() {
        if index != 0 {
            result.push('\n');
        }
        let comment = is_comment(line);
        let mut quoted = false;
        let mut chars = line.chars().peekable();
        while let Some(character) = chars.next() {
            if comment {
                result.push(if character == '\r' { '\r' } else { ' ' });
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
            } else if character == '\'' {
                quoted = true;
                result.push(' ');
            } else {
                result.push(character);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_only_linear_statements_and_preserves_unicode_offsets() {
        let body = "X <- 1; AFFICHER 'é; ''x''', X";
        let parts = straight_line_statements(body);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].1, "AFFICHER 'é; ''x''', X");
        assert_eq!(body.chars().take_while(|c| *c != 'A').count(), 8);
        assert!(
            straight_line_statements("SI X = 1 ALORS DEBUT X <- 2; AFFICHER X; FIN").is_empty()
        );
        assert!(straight_line_statements("X <- 1; ALLER EN 30").is_empty());
    }

    #[test]
    fn masks_numbered_comments_and_escaped_strings() {
        let source = "* note\n10 * note\n20 AFFICHER 'a''b*'\n30 X <- 1";
        assert!(is_blank_or_line_comment(source, 2));
        assert!(!is_blank_or_line_comment(source, 3));
        let masked = without_literals_and_comments(source);
        assert_eq!(masked.chars().count(), source.chars().count());
        assert_eq!(masked.lines().nth(2).unwrap().trim(), "20 AFFICHER");
    }
}

/// Split only simple, straight-line statements. Preserve quoted semicolons
/// and nested expressions. Complex control flow stays on its original line.
pub(super) fn straight_line_statements(body: &str) -> Vec<(usize, &str)> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut quoted = false;
    let mut chars = body.char_indices().peekable();
    while let Some((offset, ch)) = chars.next() {
        if ch == '\'' {
            if quoted && chars.peek().is_some_and(|(_, next)| *next == '\'') {
                chars.next();
            } else {
                quoted = !quoted;
            }
        } else if !quoted {
            match ch {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                ';' if depth == 0 => {
                    let raw = &body[start..offset];
                    let trimmed = raw.trim_start();
                    parts.push((start + raw.len() - trimmed.len(), trimmed.trim_end()));
                    start = offset + 1;
                }
                _ => {}
            }
        }
    }
    let raw = &body[start..];
    let trimmed = raw.trim_start();
    parts.push((start + raw.len() - trimmed.len(), trimmed.trim_end()));
    if quoted
        || depth != 0
        || parts.iter().any(|(_, part)| {
            let upper = part.to_ascii_uppercase();
            !(upper.starts_with("AFFICHER ")
                || super::debug_trace::assignment_target(part).is_some())
                || upper.starts_with("SI ")
                || upper.contains("DEBUT")
                || upper.contains("FIN")
        })
    {
        return Vec::new();
    }
    parts
}
