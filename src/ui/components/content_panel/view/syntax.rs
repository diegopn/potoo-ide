use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SyntaxRevisionKey {
    document_id: Option<u64>,
    revision: Option<u64>,
    language: Language,
}

impl SyntaxRevisionKey {
    pub(crate) fn new(document_id: Option<u64>, revision: Option<u64>, language: Language) -> Self {
        Self {
            document_id,
            revision,
            language,
        }
    }
}

pub(crate) fn should_rehighlight(
    displayed: Option<SyntaxRevisionKey>,
    current: SyntaxRevisionKey,
) -> bool {
    displayed != Some(current)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CursorHighlights {
    current_line: Option<(usize, usize)>,
    matching_delimiters: Option<(usize, usize)>,
}

pub(crate) fn make_syntax_tags(buffer: &gtk::TextBuffer) -> SyntaxTags {
    let table = buffer.tag_table();
    let keyword = gtk::TextTag::builder().name("keyword").weight(700).build();
    let string = gtk::TextTag::builder().name("string").build();
    let number = gtk::TextTag::builder().name("number").build();
    let comment = gtk::TextTag::builder().name("comment").build();
    let current_line = gtk::TextTag::builder().name("current-line").build();
    let matching_delimiter = gtk::TextTag::builder()
        .name("matching-delimiter")
        .weight(700)
        .build();
    let diagnostic_error_line = gtk::TextTag::builder()
        .name("diagnostic-error-line")
        .build();
    let diagnostic_warning_line = gtk::TextTag::builder()
        .name("diagnostic-warning-line")
        .build();
    let diagnostic_error_range = gtk::TextTag::builder()
        .name("diagnostic-error-range")
        .build();
    diagnostic_error_range.set_property("underline", gtk::pango::Underline::Error);
    let diagnostic_warning_range = gtk::TextTag::builder()
        .name("diagnostic-warning-range")
        .build();
    diagnostic_warning_range.set_property("underline", gtk::pango::Underline::Error);
    table.add(&keyword);
    table.add(&string);
    table.add(&number);
    table.add(&comment);
    table.add(&current_line);
    table.add(&matching_delimiter);
    table.add(&diagnostic_error_line);
    table.add(&diagnostic_warning_line);
    table.add(&diagnostic_error_range);
    table.add(&diagnostic_warning_range);
    SyntaxTags {
        keyword,
        string,
        number,
        comment,
        current_line,
        matching_delimiter,
        diagnostic_error_line,
        diagnostic_warning_line,
        diagnostic_error_range,
        diagnostic_warning_range,
    }
}

pub(crate) fn set_syntax_palette(tags: &SyntaxTags, dark: bool) {
    tags.keyword
        .set_property("foreground", if dark { "#78d19c" } else { "#066b42" });
    tags.string
        .set_property("foreground", if dark { "#dfb47d" } else { "#825022" });
    tags.number
        .set_property("foreground", if dark { "#b9a9e8" } else { "#55468e" });
    tags.comment
        .set_property("foreground", if dark { "#9ca8a1" } else { "#718078" });
    tags.current_line.set_property(
        "paragraph-background",
        if dark { "#282f2b" } else { "#f2f7f3" },
    );
    tags.matching_delimiter
        .set_property("background", if dark { "#416a53" } else { "#cce8d8" });
    tags.matching_delimiter
        .set_property("foreground", if dark { "#ffffff" } else { "#075b3e" });
    let error_line = if dark {
        gtk::gdk::RGBA::new(0.62, 0.17, 0.17, 0.22)
    } else {
        gtk::gdk::RGBA::new(0.91, 0.28, 0.25, 0.14)
    };
    let warning_line = if dark {
        gtk::gdk::RGBA::new(0.58, 0.42, 0.13, 0.2)
    } else {
        gtk::gdk::RGBA::new(0.93, 0.68, 0.17, 0.16)
    };
    let error_underline = if dark {
        gtk::gdk::RGBA::new(1.0, 0.43, 0.39, 1.0)
    } else {
        gtk::gdk::RGBA::new(0.78, 0.12, 0.1, 1.0)
    };
    let warning_underline = if dark {
        gtk::gdk::RGBA::new(1.0, 0.78, 0.24, 1.0)
    } else {
        gtk::gdk::RGBA::new(0.66, 0.43, 0.03, 1.0)
    };
    tags.diagnostic_error_line
        .set_property("paragraph-background-rgba", error_line);
    tags.diagnostic_warning_line
        .set_property("paragraph-background-rgba", warning_line);
    tags.diagnostic_error_range
        .set_property("underline-rgba", error_underline);
    tags.diagnostic_warning_range
        .set_property("underline-rgba", warning_underline);
}

pub(crate) fn highlight_buffer(
    buffer: &gtk::TextBuffer,
    language: Language,
    tags: &SyntaxTags,
) -> Vec<(usize, usize)> {
    let start = buffer.start_iter();
    let end = buffer.end_iter();
    for tag in [
        &tags.keyword,
        &tags.string,
        &tags.number,
        &tags.comment,
        &tags.current_line,
        &tags.matching_delimiter,
    ] {
        buffer.remove_tag(tag, &start, &end);
    }
    let source = buffer.text(&start, &end, false);
    let chars: Vec<char> = source.chars().collect();
    let mut index = 0;

    while index < chars.len() {
        if matches!(
            language,
            Language::GPortugol
                | Language::Calango
                | Language::PseInt
                | Language::Sl
                | Language::ApCsp
        ) && chars[index] == '/'
        {
            let comment_end = match chars.get(index + 1) {
                Some('/') => {
                    let mut end = index + 2;
                    while end < chars.len() && chars[end] != '\n' {
                        end += 1;
                    }
                    Some(end)
                }
                Some('*') => {
                    let mut end = index + 2;
                    while end + 1 < chars.len() && !(chars[end] == '*' && chars[end + 1] == '/') {
                        end += 1;
                    }
                    Some(if end + 1 < chars.len() {
                        end + 2
                    } else {
                        chars.len()
                    })
                }
                _ => None,
            };
            if let Some(end) = comment_end {
                apply_tag_range(buffer, &tags.comment, index, end);
                index = end;
                continue;
            }
        }

        if chars[index] == '"' {
            let first = index;
            index += 1;
            while index < chars.len() {
                if chars[index] == '\\' {
                    index = (index + 2).min(chars.len());
                    continue;
                }
                let closes_string = chars[index] == '"';
                index += 1;
                if closes_string {
                    break;
                }
            }
            apply_tag_range(buffer, &tags.string, first, index);
            continue;
        }

        if language == Language::Calango && chars[index] == '\'' {
            let first = index;
            index += 1;
            while index < chars.len() {
                if chars[index] == '\\' {
                    index = (index + 2).min(chars.len());
                    continue;
                }
                let closes_character = chars[index] == '\'';
                index += 1;
                if closes_character {
                    break;
                }
            }
            apply_tag_range(buffer, &tags.string, first, index);
            continue;
        }

        if chars[index].is_alphabetic() || chars[index] == '_' {
            let first = index;
            index += 1;
            while index < chars.len() && (chars[index].is_alphanumeric() || chars[index] == '_') {
                index += 1;
            }
            let word: String = chars[first..index].iter().collect();
            if language.keywords().contains(&word.as_str()) {
                apply_tag_range(buffer, &tags.keyword, first, index);
            }
            continue;
        }

        if chars[index].is_ascii_digit() {
            let first = index;
            index += 1;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
            apply_tag_range(buffer, &tags.number, first, index);
            continue;
        }

        index += 1;
    }

    matching_delimiters(&chars, language)
}

pub(crate) fn update_cursor_highlights(
    buffer: &gtk::TextBuffer,
    tags: &SyntaxTags,
    delimiters: &[(usize, usize)],
    displayed: CursorHighlights,
) -> CursorHighlights {
    let cursor = buffer.iter_at_offset(buffer.cursor_position());
    let current_line = buffer.iter_at_line(cursor.line()).map(|mut line| {
        let first = line.offset() as usize;
        line.forward_to_line_end();
        (first, line.offset() as usize)
    });
    if displayed.current_line != current_line {
        if let Some((first, last)) = displayed.current_line {
            remove_tag_range(buffer, &tags.current_line, first, last);
        }
        if let Some((first, last)) = current_line {
            apply_tag_range(buffer, &tags.current_line, first, last);
        }
    }

    let matching_delimiters = matching_delimiter_at_cursor(delimiters, cursor.offset())
        .map(|(first, second)| (first.min(second), first.max(second)));
    if displayed.matching_delimiters != matching_delimiters {
        if let Some((first, second)) = displayed.matching_delimiters {
            remove_tag_range(buffer, &tags.matching_delimiter, first, first + 1);
            remove_tag_range(buffer, &tags.matching_delimiter, second, second + 1);
        }
        if let Some((first, second)) = matching_delimiters {
            apply_tag_range(buffer, &tags.matching_delimiter, first, first + 1);
            apply_tag_range(buffer, &tags.matching_delimiter, second, second + 1);
        }
    }

    CursorHighlights {
        current_line,
        matching_delimiters,
    }
}

fn matching_delimiters(chars: &[char], language: Language) -> Vec<(usize, usize)> {
    let mut delimiters = Vec::new();
    let mut open = Vec::<(usize, char)>::new();
    let mut index = 0;

    while index < chars.len() {
        let current = chars[index];
        let next = chars.get(index + 1).copied();

        if current == '"' || current == '\'' {
            let quote = current;
            index += 1;
            while index < chars.len() {
                if chars[index] == '\\' {
                    index = (index + 2).min(chars.len());
                    continue;
                }
                let closes_string = chars[index] == quote;
                index += 1;
                if closes_string {
                    break;
                }
            }
            continue;
        }

        if current == '/' && next == Some('/') {
            index += 2;
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }

        if language == Language::Potigol && current == '#' {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }

        if matches!(
            language,
            Language::Portugol | Language::GPortugol | Language::Calango | Language::PseInt
        ) && current == '/'
            && next == Some('*')
        {
            index += 2;
            let mut closed = false;
            while index + 1 < chars.len() {
                if chars[index] == '*' && chars[index + 1] == '/' {
                    index += 2;
                    closed = true;
                    break;
                }
                index += 1;
            }
            if !closed {
                break;
            }
            continue;
        }

        if language == Language::Visualg && current == '{' {
            while index < chars.len() && chars[index] != '}' {
                index += 1;
            }
            index = (index + 1).min(chars.len());
            continue;
        }

        if matches!(current, '{' | '(' | '[') {
            open.push((index, current));
        } else if let Some(expected_open) = matching_open(current) {
            if open
                .last()
                .is_some_and(|(_, delimiter)| *delimiter == expected_open)
            {
                if let Some((opening_index, _)) = open.pop() {
                    delimiters.push((opening_index, index));
                    delimiters.push((index, opening_index));
                }
            }
        }

        index += 1;
    }

    delimiters.sort_unstable_by_key(|(offset, _)| *offset);
    delimiters
}

fn matching_delimiter_at_cursor(
    delimiters: &[(usize, usize)],
    cursor_offset: i32,
) -> Option<(usize, usize)> {
    let cursor = usize::try_from(cursor_offset).unwrap_or(0);
    let current = Some(cursor);
    let previous = cursor.checked_sub(1);
    current
        .and_then(|offset| delimiter_partner(delimiters, offset).map(|partner| (offset, partner)))
        .or_else(|| {
            previous.and_then(|offset| {
                delimiter_partner(delimiters, offset).map(|partner| (offset, partner))
            })
        })
}

fn delimiter_partner(delimiters: &[(usize, usize)], offset: usize) -> Option<usize> {
    delimiters
        .binary_search_by_key(&offset, |(delimiter, _)| *delimiter)
        .ok()
        .map(|index| delimiters[index].1)
}

fn remove_tag_range(buffer: &gtk::TextBuffer, tag: &gtk::TextTag, first: usize, last: usize) {
    if first >= last {
        return;
    }
    let start = buffer.iter_at_offset(first as i32);
    let end = buffer.iter_at_offset(last as i32);
    buffer.remove_tag(tag, &start, &end);
}

fn matching_open(closing: char) -> Option<char> {
    match closing {
        '}' => Some('{'),
        ')' => Some('('),
        ']' => Some('['),
        _ => None,
    }
}

pub(super) fn apply_tag_range(
    buffer: &gtk::TextBuffer,
    tag: &gtk::TextTag,
    first: usize,
    last: usize,
) {
    if first >= last {
        return;
    }
    let start = buffer.iter_at_offset(first as i32);
    let end = buffer.iter_at_offset(last as i32);
    buffer.apply_tag(tag, &start, &end);
}

#[cfg(test)]
mod syntax_cache_tests {
    use super::{
        SyntaxRevisionKey, matching_delimiter_at_cursor, matching_delimiters, should_rehighlight,
    };
    use crate::languages::model::Language;

    #[test]
    fn delimiter_cache_ignores_strings_and_comments_and_uses_character_offsets() {
        let source = "βf(\"(]\") // [\n{ }";
        let chars: Vec<char> = source.chars().collect();

        let delimiters = matching_delimiters(&chars, Language::GPortugol);

        assert_eq!(delimiters, vec![(2, 7), (7, 2), (14, 16), (16, 14)]);
        assert_eq!(matching_delimiter_at_cursor(&delimiters, 3), Some((2, 7)));
        assert_eq!(matching_delimiter_at_cursor(&delimiters, 7), Some((7, 2)));
        assert_eq!(
            matching_delimiter_at_cursor(&delimiters, chars.len() as i32),
            Some((16, 14))
        );
    }

    #[test]
    fn delimiter_cache_keeps_each_dialects_comment_rules() {
        let fixtures = [
            (Language::Calango, "f(']')", vec![(1, 5), (5, 1)]),
            (Language::Potigol, "f(1) # ]", vec![(1, 3), (3, 1)]),
            (Language::Visualg, "f(1) { ] }", vec![(1, 3), (3, 1)]),
            (Language::Portugol, "f(1) /* ] */", vec![(1, 3), (3, 1)]),
        ];

        for (language, source, expected) in fixtures {
            let chars: Vec<char> = source.chars().collect();
            assert_eq!(matching_delimiters(&chars, language), expected);
        }
    }

    #[test]
    fn syntax_cache_invalidates_when_document_source_or_language_changes() {
        let initial = SyntaxRevisionKey::new(Some(10), Some(4), Language::GPortugol);

        assert!(!should_rehighlight(Some(initial), initial));
        assert!(should_rehighlight(
            Some(initial),
            SyntaxRevisionKey::new(Some(10), Some(5), Language::GPortugol),
        ));
        assert!(should_rehighlight(
            Some(initial),
            SyntaxRevisionKey::new(Some(11), Some(4), Language::GPortugol),
        ));
        assert!(should_rehighlight(
            Some(initial),
            SyntaxRevisionKey::new(Some(10), Some(4), Language::Visualg),
        ));
    }
}
