mod queue;
pub(crate) use queue::HighlightQueue;

use super::*;
use crate::features::source::{RegionKind, visit_regions_cancellable};
use std::ops::Range;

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

    pub(crate) fn same_document_language(self, other: Self) -> bool {
        self.document_id == other.document_id && self.language == other.language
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SyntaxEdit {
    start: usize,
    old_end: usize,
    new_end: usize,
    requires_full_rehighlight: bool,
}

impl SyntaxEdit {
    pub(crate) fn insertion(iter: &gtk::TextIter, text: &str, tags: &SyntaxTags) -> Self {
        let start = iter.offset().max(0) as usize;
        let inserted_chars = text.chars().count();
        let indentation = is_horizontal_space(text) && is_indentation_position(iter, tags);
        let touches_lexical_boundary = !indentation
            && (text.chars().any(is_lexical_boundary)
                || has_lexical_boundary_before(iter)
                || has_lexical_boundary_after(iter)
                || iter.has_tag(&tags.string)
                || iter.has_tag(&tags.comment));

        Self {
            start,
            old_end: start,
            new_end: start.saturating_add(inserted_chars),
            requires_full_rehighlight: touches_lexical_boundary,
        }
    }

    pub(crate) fn deletion(
        buffer: &gtk::TextBuffer,
        start: &gtk::TextIter,
        end: &gtk::TextIter,
        tags: &SyntaxTags,
    ) -> Self {
        let first = start.offset().max(0) as usize;
        let last = end.offset().max(0) as usize;
        let deleted = buffer.text(start, end, false);
        let indentation = is_horizontal_space(&deleted)
            && is_indentation_position(start, tags)
            && !end.has_tag(&tags.string)
            && !end.has_tag(&tags.comment);
        let touches_lexical_boundary = !indentation
            && (deleted.chars().any(is_lexical_boundary)
                || has_lexical_boundary_before(start)
                || has_lexical_boundary_after(end)
                || start.has_tag(&tags.string)
                || start.has_tag(&tags.comment)
                || end.has_tag(&tags.string)
                || end.has_tag(&tags.comment));

        Self {
            start: first,
            old_end: last,
            new_end: first,
            requires_full_rehighlight: touches_lexical_boundary,
        }
    }
}

fn is_horizontal_space(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| matches!(character, ' ' | '\t'))
}

fn is_indentation_position(iter: &gtk::TextIter, tags: &SyntaxTags) -> bool {
    if iter.has_tag(&tags.string) || iter.has_tag(&tags.comment) {
        return false;
    }
    let mut previous = iter.clone();
    while previous.backward_char() {
        if previous.has_tag(&tags.string) || previous.has_tag(&tags.comment) {
            return false;
        }
        match previous.char() {
            '\n' | '\r' => return true,
            ' ' | '\t' => {}
            _ => return false,
        }
    }
    true
}

fn is_lexical_boundary(character: char) -> bool {
    matches!(
        character,
        '\r' | '\n' | '!' | '/' | '*' | '"' | '\'' | '\\' | '#' | '{' | '}' | '(' | ')' | '[' | ']'
    )
}

fn has_lexical_boundary_before(iter: &gtk::TextIter) -> bool {
    let mut previous = iter.clone();
    previous.backward_char() && is_lexical_boundary(previous.char())
}

fn has_lexical_boundary_after(iter: &gtk::TextIter) -> bool {
    !iter.is_end() && is_lexical_boundary(iter.char())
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
    apply_syntax_highlights(buffer, &source, 0, language, tags, true)
}

pub(crate) fn highlight_buffer_incrementally(
    buffer: &gtk::TextBuffer,
    language: Language,
    tags: &SyntaxTags,
    delimiters: &mut [(usize, usize)],
    edit: SyntaxEdit,
) -> bool {
    let char_count = buffer.char_count().max(0) as usize;
    if edit.requires_full_rehighlight || edit.start > char_count || edit.new_end > char_count {
        return false;
    }

    let mut range_start = buffer.iter_at_offset(edit.start as i32);
    range_start.set_line_offset(0);
    if range_start.has_tag(&tags.string) || range_start.has_tag(&tags.comment) {
        return false;
    }
    let first = range_start.offset().max(0) as usize;
    let mut range_end = buffer.iter_at_offset(edit.new_end as i32);
    range_end.forward_to_line_end();
    let last = range_end.offset().max(0) as usize;

    for tag in [
        &tags.keyword,
        &tags.string,
        &tags.number,
        &tags.comment,
        &tags.current_line,
    ] {
        remove_tag_range(buffer, tag, first, last);
    }

    let start_iter = buffer.iter_at_offset(first as i32);
    let end_iter = buffer.iter_at_offset(last as i32);
    let source = buffer.text(&start_iter, &end_iter, false);
    if language.profile().lexer.line_comment_filter.is_some() && source.contains('*') {
        // Editing a numbered line can turn the rest of it into a comment.
        return false;
    }
    apply_syntax_highlights(buffer, &source, first, language, tags, false);

    let offset_delta = edit.new_end as isize - edit.old_end as isize;
    for (offset, partner) in delimiters {
        *offset = shift_edit_offset(*offset, edit.old_end, offset_delta);
        *partner = shift_edit_offset(*partner, edit.old_end, offset_delta);
    }
    true
}

pub(crate) fn rebase_cursor_highlights(
    displayed: CursorHighlights,
    edit: SyntaxEdit,
) -> CursorHighlights {
    let offset_delta = edit.new_end as isize - edit.old_end as isize;
    let line_touched = |(first, last): (usize, usize)| {
        if edit.start == edit.old_end {
            first <= edit.start && edit.start <= last
        } else {
            first < edit.old_end && edit.start <= last
        }
    };
    let current_line = displayed.current_line.and_then(|range| {
        (!line_touched(range)).then(|| {
            (
                shift_edit_offset(range.0, edit.old_end, offset_delta),
                shift_edit_offset(range.1, edit.old_end, offset_delta),
            )
        })
    });
    let matching_delimiters = displayed.matching_delimiters.map(|(first, second)| {
        (
            shift_edit_offset(first, edit.old_end, offset_delta),
            shift_edit_offset(second, edit.old_end, offset_delta),
        )
    });

    CursorHighlights {
        current_line,
        matching_delimiters,
    }
}

fn shift_edit_offset(offset: usize, old_end: usize, offset_delta: isize) -> usize {
    if offset < old_end {
        offset
    } else {
        offset.saturating_add_signed(offset_delta)
    }
}

fn syntax_regions(
    source: &str,
    language: Language,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<(Range<usize>, RegionKind)>> {
    let mut regions = Vec::new();
    let (mut byte, mut position) = (0, 0);
    let complete = visit_regions_cancellable(
        source,
        &language.profile().lexer,
        |range, kind, _| {
            let first = position + source[byte..range.start].chars().count();
            byte = range.end;
            position = first + source[range].chars().count();
            regions.push((first..position, kind));
        },
        cancelled,
    );
    complete.then_some(regions)
}

#[derive(Clone, Copy)]
enum HighlightKind {
    Keyword,
    String,
    Number,
    Comment,
}

struct HighlightPlan {
    spans: Vec<(Range<usize>, HighlightKind)>,
    delimiters: Vec<(usize, usize)>,
}

fn highlight_plan(
    source: &str,
    language: Language,
    pair_delimiters: bool,
    cancelled: impl Fn() -> bool,
) -> Option<HighlightPlan> {
    let chars: Vec<char> = source.chars().collect();
    if cancelled() {
        return None;
    }
    let regions = syntax_regions(source, language, &cancelled)?;
    if cancelled() {
        return None;
    }
    let mut next = regions.iter().peekable();
    let profile = language.profile();
    let mut spans = Vec::new();
    let mut index = 0;
    let mut next_check = 0;
    while index < chars.len() {
        if index >= next_check {
            if cancelled() {
                return None;
            }
            next_check = index.saturating_add(4096);
        }
        if let Some((range, kind)) = next.next_if(|(range, _)| range.start == index) {
            let kind = match kind {
                RegionKind::Literal => HighlightKind::String,
                RegionKind::Comment => HighlightKind::Comment,
            };
            spans.push((range.clone(), kind));
            index = range.end;
            continue;
        }
        if chars[index].is_alphabetic() || chars[index] == '_' {
            let first = index;
            index += 1;
            while index < chars.len() && (profile.identifier_char)(chars[index]) {
                index += 1;
            }
            let word: String = chars[first..index].iter().collect();
            let is_keyword = if !profile.case_sensitive_keywords {
                let uppercase = word.to_uppercase();
                language
                    .keywords()
                    .iter()
                    .any(|keyword| keyword.to_uppercase() == uppercase)
            } else {
                language.keywords().contains(&word.as_str())
            };
            if is_keyword {
                spans.push((first..index, HighlightKind::Keyword));
            }
            continue;
        }
        if chars[index].is_ascii_digit() {
            let first = index;
            index += 1;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
            spans.push((first..index, HighlightKind::Number));
            continue;
        }
        index += 1;
    }
    if cancelled() {
        return None;
    }
    let delimiters = if pair_delimiters {
        matching_delimiters(&chars, &regions, &cancelled)?
    } else {
        Vec::new()
    };
    if cancelled() {
        return None;
    }
    Some(HighlightPlan { spans, delimiters })
}

fn apply_highlight_span(
    buffer: &gtk::TextBuffer,
    tags: &SyntaxTags,
    range: Range<usize>,
    kind: HighlightKind,
    base: usize,
) {
    let tag = match kind {
        HighlightKind::Keyword => &tags.keyword,
        HighlightKind::String => &tags.string,
        HighlightKind::Number => &tags.number,
        HighlightKind::Comment => &tags.comment,
    };
    apply_tag_range(buffer, tag, base + range.start, base + range.end);
}

fn apply_syntax_highlights(
    buffer: &gtk::TextBuffer,
    source: &str,
    base_offset: usize,
    language: Language,
    tags: &SyntaxTags,
    pair_delimiters: bool,
) -> Vec<(usize, usize)> {
    let plan = highlight_plan(source, language, pair_delimiters, || false)
        .expect("uncancellable highlighting completes");
    for (range, kind) in plan.spans {
        apply_highlight_span(buffer, tags, range, kind, base_offset);
    }
    plan.delimiters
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

fn matching_delimiters(
    chars: &[char],
    regions: &[(Range<usize>, RegionKind)],
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<(usize, usize)>> {
    let mut delimiters = Vec::new();
    let mut open = Vec::<(usize, char)>::new();
    let mut next = regions.iter().peekable();
    let mut index = 0;

    let mut next_check = 0;
    while index < chars.len() {
        if index >= next_check {
            if cancelled() {
                return None;
            }
            next_check = index.saturating_add(4096);
        }
        if let Some((range, _)) = next.next_if(|(range, _)| range.start == index) {
            index = range.end;
            continue;
        }
        let current = chars[index];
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
    Some(delimiters)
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
        CursorHighlights, SyntaxEdit, SyntaxRevisionKey, highlight_buffer,
        highlight_buffer_incrementally, make_syntax_tags, matching_delimiter_at_cursor,
        matching_delimiters, rebase_cursor_highlights, should_rehighlight, syntax_regions,
    };
    use crate::languages::model::Language;
    use gtk::prelude::*;

    fn assert_incremental_matches_full_highlighting(
        buffer: &gtk::TextBuffer,
        tags: &super::SyntaxTags,
        language: Language,
        delimiters: &[(usize, usize)],
    ) {
        let start = buffer.start_iter();
        let end = buffer.end_iter();
        let source = buffer.text(&start, &end, false);
        let expected_buffer = gtk::TextBuffer::new(None);
        expected_buffer.set_text(&source);
        let expected_tags = make_syntax_tags(&expected_buffer);
        let expected_delimiters = highlight_buffer(&expected_buffer, language, &expected_tags);

        for (actual_tag, expected_tag) in [
            (&tags.keyword, &expected_tags.keyword),
            (&tags.string, &expected_tags.string),
            (&tags.number, &expected_tags.number),
            (&tags.comment, &expected_tags.comment),
        ] {
            let actual = (0..buffer.char_count().max(0))
                .map(|offset| buffer.iter_at_offset(offset).has_tag(actual_tag))
                .collect::<Vec<_>>();
            let expected = (0..expected_buffer.char_count().max(0))
                .map(|offset| expected_buffer.iter_at_offset(offset).has_tag(expected_tag))
                .collect::<Vec<_>>();
            assert_eq!(actual, expected, "source: {source:?}");
        }

        assert_eq!(delimiters, expected_delimiters);
    }

    fn assert_incremental_edit_matches_full_highlighting(
        language: Language,
        source: &str,
        start_offset: i32,
        end_offset: i32,
        replacement: &str,
    ) {
        let buffer = gtk::TextBuffer::new(None);
        buffer.set_text(source);
        let tags = make_syntax_tags(&buffer);
        let mut delimiters = highlight_buffer(&buffer, language, &tags);
        let mut start = buffer.iter_at_offset(start_offset);
        let mut end = buffer.iter_at_offset(end_offset);
        let edit = if start_offset == end_offset {
            SyntaxEdit::insertion(&start, replacement, &tags)
        } else {
            SyntaxEdit::deletion(&buffer, &start, &end, &tags)
        };

        if start_offset == end_offset {
            buffer.insert(&mut start, replacement);
        } else {
            buffer.delete(&mut start, &mut end);
        }

        assert!(highlight_buffer_incrementally(
            &buffer,
            language,
            &tags,
            &mut delimiters,
            edit,
        ));
        assert_incremental_matches_full_highlighting(&buffer, &tags, language, &delimiters);
    }

    #[test]
    fn delimiter_cache_ignores_strings_and_comments_and_uses_character_offsets() {
        let source = "βf(\"(]\") // [\n{ }";
        let chars: Vec<char> = source.chars().collect();

        let delimiters = matching_delimiters(
            &chars,
            &syntax_regions(source, Language::GPortugol, &|| false).unwrap(),
            &|| false,
        )
        .unwrap();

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
            assert_eq!(
                matching_delimiters(
                    &chars,
                    &syntax_regions(source, language, &|| false).unwrap(),
                    &|| false
                )
                .unwrap(),
                expected
            );
        }
    }

    #[test]
    fn glossa_delimiters_ignore_escaped_quotes_and_comments_until_line_end() {
        let source = "α('!'' ]') ! (\nβ[1]";
        let chars: Vec<_> = source.chars().collect();
        let pairs = matching_delimiters(
            &chars,
            &syntax_regions(source, Language::Glossa, &|| false).unwrap(),
            &|| false,
        )
        .unwrap();
        let opening = chars.iter().position(|c| *c == '(').unwrap();
        let closing = chars.iter().position(|c| *c == ')').unwrap();
        let bracket = chars.iter().rposition(|c| *c == '[').unwrap();
        assert_eq!(
            pairs,
            vec![
                (opening, closing),
                (closing, opening),
                (bracket, bracket + 2),
                (bracket + 2, bracket),
            ]
        );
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

    #[test]
    #[ignore = "requires a GTK display; run with xvfb-run"]
    fn incremental_highlighting_matches_full_after_unicode_insertions_and_deletions() {
        gtk::init().expect("GTK should initialize under Xvfb");
        let source = "α\nvalor = 2\nimprima(valor)";
        for language in Language::ALL {
            assert_incremental_edit_matches_full_highlighting(language, source, 4, 4, "ç");
            assert_incremental_edit_matches_full_highlighting(language, source, 3, 4, "");
            let indented = "inicio\n  valor = 2\nfim";
            assert_incremental_edit_matches_full_highlighting(language, indented, 7, 7, " ");
            assert_incremental_edit_matches_full_highlighting(language, indented, 8, 8, "\t");
            assert_incremental_edit_matches_full_highlighting(language, indented, 7, 9, "");
        }
    }

    #[test]
    fn large_buffer_highlight_measurements() {
        if std::env::var_os("POTOO_MEASURE_LARGE").is_none() {
            return;
        }
        gtk::init().expect("GTK should initialize under Xvfb");
        let line = "    escreva(\"teste\")\n";
        for bytes in [100_000, 1_000_000, 5_000_000] {
            let source = format!(
                "programa {{\n  funcao inicio() {{\n{}  }}\n}}\n",
                line.repeat(bytes / line.len())
            );
            let buffer = gtk::TextBuffer::new(None);
            buffer.set_text(&source);
            let tags = make_syntax_tags(&buffer);
            let start = std::time::Instant::now();
            let delimiters = highlight_buffer(&buffer, Language::Portugol, &tags);
            let elapsed = start.elapsed();
            eprintln!(
                "bytes={} full_highlight={elapsed:?} delimiters={}",
                source.len(),
                delimiters.len()
            );
            assert!(!delimiters.is_empty());
        }
    }

    #[test]
    fn cursor_highlights_rebase_after_edits_outside_the_highlighted_line() {
        let displayed = CursorHighlights {
            current_line: Some((12, 20)),
            matching_delimiters: Some((15, 22)),
        };
        let edit = SyntaxEdit {
            start: 5,
            old_end: 5,
            new_end: 7,
            requires_full_rehighlight: false,
        };

        assert_eq!(
            rebase_cursor_highlights(displayed, edit),
            CursorHighlights {
                current_line: Some((14, 22)),
                matching_delimiters: Some((17, 24)),
            }
        );
    }
}
