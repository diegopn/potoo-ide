use super::LineEndingPolicy;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceTokenKind {
    Word,
    Literal,
    Symbol(char),
    Newline,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceToken {
    pub(crate) kind: SourceTokenKind,
    pub(crate) byte_range: Range<usize>,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QuoteRule {
    pub(crate) delimiter: char,
    pub(crate) escape: Option<char>,
    pub(crate) doubled_delimiter: bool,
    pub(crate) allows_newlines: bool,
    pub(crate) allows_escaped_newlines: bool,
    pub(crate) allows_carriage_returns: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineCommentTerminator {
    AnyNewline,
    LfOrCrlf,
    LfOrCrlfRejectStandaloneCr,
    LfOnly,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LexerConfig<'a> {
    pub(crate) line_comments: &'a [&'a str],
    pub(crate) line_comment_filter: Option<fn(&str, usize) -> bool>,
    pub(crate) line_comment_terminator: LineCommentTerminator,
    pub(crate) line_endings: LineEndingPolicy,
    pub(crate) bare_cr_advances_line_without_separator: bool,
    pub(crate) interpolated_strings: bool,
    pub(crate) block_comments: &'a [(&'a str, &'a str)],
    pub(crate) quote_rules: &'a [QuoteRule],
    pub(crate) hyphenated_words: &'a [&'a str],
    pub(crate) ignore_leading_bom: bool,
}

pub(crate) fn token_text<'a>(source: &'a str, token: &SourceToken) -> Option<&'a str> {
    source.get(token.byte_range.clone())
}

pub(crate) fn source_view(source: &str, tokens: &[SourceToken], preserve_literals: bool) -> String {
    let mut result = String::with_capacity(source.len());
    let mut cursor = 0;

    for token in tokens {
        let range = token.byte_range.clone();
        let Some(gap) = source.get(cursor..range.start) else {
            continue;
        };
        result.extend(gap.chars().map(mask_comment_character));
        let Some(text) = token_text(source, token) else {
            continue;
        };
        if token.kind == SourceTokenKind::Literal && !preserve_literals {
            result.extend(text.chars().map(mask_literal_character));
        } else {
            result.push_str(text);
        }
        cursor = range.end;
    }

    if let Some(gap) = source.get(cursor..) {
        result.extend(gap.chars().map(mask_comment_character));
    }
    result
}

fn mask_comment_character(character: char) -> char {
    if character.is_whitespace() || character == '\u{feff}' {
        character
    } else {
        ' '
    }
}

fn mask_literal_character(character: char) -> char {
    if matches!(character, '\n' | '\r' | '\t') {
        character
    } else {
        ' '
    }
}

pub(crate) fn tokenize(source: &str, config: &LexerConfig<'_>) -> Vec<SourceToken> {
    let mut tokens = Vec::new();
    scan(
        source,
        config,
        |token| tokens.push(token),
        |_, _, _| {},
        &|| false,
    );
    tokens
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RegionKind {
    Comment,
    Literal,
}

// Regions include comments (omitted from parser tokens) and whether the closing
// delimiter was consumed. An unfinished region still owns the cursor at EOF.
pub(crate) fn visit_regions(
    source: &str,
    config: &LexerConfig<'_>,
    visit: impl FnMut(Range<usize>, RegionKind, bool),
) {
    scan(source, config, |_| {}, visit, &|| false);
}

pub(crate) fn visit_regions_cancellable(
    source: &str,
    config: &LexerConfig<'_>,
    visit: impl FnMut(Range<usize>, RegionKind, bool),
    cancelled: &dyn Fn() -> bool,
) -> bool {
    scan(source, config, |_| {}, visit, cancelled)
}

fn scan(
    source: &str,
    config: &LexerConfig<'_>,
    mut emit: impl FnMut(SourceToken),
    mut region: impl FnMut(Range<usize>, RegionKind, bool),
    cancelled: &dyn Fn() -> bool,
) -> bool {
    let mut offset = if config.ignore_leading_bom {
        source
            .strip_prefix('\u{feff}')
            .map_or(0, |without_bom| source.len() - without_bom.len())
    } else {
        0
    };
    let (mut line, mut column) = (1, 1);

    let mut next_check = 0;
    while offset < source.len() {
        if offset >= next_check {
            if cancelled() {
                return false;
            }
            next_check = offset.saturating_add(4096);
        }
        if config.bare_cr_advances_line_without_separator
            && source[offset..].starts_with('\r')
            && !source[offset..].starts_with("\r\n")
        {
            offset += 1;
            line += 1;
            column = 1;
            continue;
        }
        if newline_width(source, offset, config.line_endings).is_some() {
            push_newline(
                source,
                &mut emit,
                &mut offset,
                &mut line,
                &mut column,
                config.line_endings,
            );
            continue;
        }

        let Some(character) = char_at(source, offset) else {
            break;
        };

        if character.is_whitespace() {
            advance_character(&mut offset, &mut column, character);
            continue;
        }

        if let Some(comment) = config
            .line_comments
            .iter()
            .filter(|comment| !comment.is_empty() && source[offset..].starts_with(**comment))
            .max_by_key(|comment| comment.len())
            .filter(|_| {
                config
                    .line_comment_filter
                    .is_none_or(|accept| accept(source, offset))
            })
        {
            let start = offset;
            advance_text(&mut offset, &mut column, comment);
            while offset < source.len()
                && !line_comment_ends(
                    source,
                    offset,
                    config.line_comment_terminator,
                    config.line_endings,
                )
            {
                if config.line_comment_terminator == LineCommentTerminator::LfOrCrlf
                    && source[offset..].starts_with('\r')
                {
                    offset += 1;
                    line += 1;
                    column = 1;
                    continue;
                }
                let Some(current) = char_at(source, offset) else {
                    break;
                };
                advance_character(&mut offset, &mut column, current);
            }
            region(start..offset, RegionKind::Comment, false);
            continue;
        }

        if let Some((opener, closer)) = config
            .block_comments
            .iter()
            .filter(|(opener, _)| !opener.is_empty() && source[offset..].starts_with(*opener))
            .max_by_key(|(opener, _)| opener.len())
        {
            let start = offset;
            let mut closed = false;
            advance_text(&mut offset, &mut column, opener);
            while offset < source.len() {
                if source[offset..].starts_with(*closer) {
                    advance_text(&mut offset, &mut column, closer);
                    closed = true;
                    break;
                }
                if newline_width(source, offset, config.line_endings).is_some() {
                    push_newline(
                        source,
                        &mut emit,
                        &mut offset,
                        &mut line,
                        &mut column,
                        config.line_endings,
                    );
                    continue;
                }
                let Some(current) = char_at(source, offset) else {
                    break;
                };
                advance_character(&mut offset, &mut column, current);
            }
            region(start..offset, RegionKind::Comment, closed);
            continue;
        }

        if let Some(rule) = config
            .quote_rules
            .iter()
            .find(|rule| rule.delimiter == character)
        {
            let start = offset;
            let start_line = line;
            let start_column = column;
            let (end, end_line, end_column, closed) =
                scan_literal(source, config, *rule, offset, line, column);
            (offset, line, column) = (end, end_line, end_column);
            region(start..offset, RegionKind::Literal, closed);
            emit(SourceToken {
                kind: SourceTokenKind::Literal,
                byte_range: start..offset,
                line: start_line,
                column: start_column,
            });
            continue;
        }

        if is_word_start(character) {
            let start = offset;
            let start_line = line;
            let start_column = column;

            if let Some(keyword) = config.hyphenated_words.iter().find(|keyword| {
                source[offset..].starts_with(**keyword)
                    && char_at(source, offset + keyword.len())
                        .is_none_or(|next| !is_word_continue(next))
            }) {
                advance_text(&mut offset, &mut column, keyword);
                emit(SourceToken {
                    kind: SourceTokenKind::Word,
                    byte_range: start..offset,
                    line: start_line,
                    column: start_column,
                });
                continue;
            }

            advance_character(&mut offset, &mut column, character);
            while let Some(current) = char_at(source, offset) {
                if is_word_continue(current) {
                    advance_character(&mut offset, &mut column, current);
                    continue;
                }
                break;
            }
            emit(SourceToken {
                kind: SourceTokenKind::Word,
                byte_range: start..offset,
                line: start_line,
                column: start_column,
            });
            continue;
        }

        let start = offset;
        let start_line = line;
        let start_column = column;
        advance_character(&mut offset, &mut column, character);
        emit(SourceToken {
            kind: SourceTokenKind::Symbol(character),
            byte_range: start..offset,
            line: start_line,
            column: start_column,
        });
    }
    !cancelled()
}

fn scan_literal(
    source: &str,
    config: &LexerConfig<'_>,
    rule: QuoteRule,
    mut offset: usize,
    mut line: usize,
    mut column: usize,
) -> (usize, usize, usize, bool) {
    let character = rule.delimiter;
    let mut closed = false;
    advance_character(&mut offset, &mut column, character);

    while offset < source.len() {
        if let Some(width) = newline_width(source, offset, config.line_endings) {
            if !rule.allows_newlines {
                break;
            }
            offset += width;
            line += 1;
            column = 1;
            continue;
        }
        let Some(current) = char_at(source, offset) else {
            break;
        };
        if !rule.allows_newlines && !rule.allows_carriage_returns && current == '\r' {
            break;
        }
        if rule.escape == Some(current) {
            advance_character(&mut offset, &mut column, current);
            if let Some(width) = newline_width(source, offset, config.line_endings) {
                if !rule.allows_escaped_newlines {
                    break;
                }
                offset += width;
                line += 1;
                column = 1;
                continue;
            }
            if !rule.allows_newlines
                && !rule.allows_carriage_returns
                && char_at(source, offset) == Some('\r')
            {
                break;
            }
            if let Some(escaped) = char_at(source, offset) {
                advance_character(&mut offset, &mut column, escaped);
            }
            continue;
        }
        if config.interpolated_strings && rule.delimiter == '"' && current == '{' {
            if let Some(end) = interpolation_end(source, offset) {
                advance_to_offset(
                    source,
                    end,
                    &mut offset,
                    &mut line,
                    &mut column,
                    config.line_endings,
                );
            } else {
                advance_to_offset(
                    source,
                    source.len(),
                    &mut offset,
                    &mut line,
                    &mut column,
                    config.line_endings,
                );
                break;
            }
            continue;
        }
        if current == rule.delimiter {
            let after_delimiter = offset + current.len_utf8();
            if rule.doubled_delimiter && source[after_delimiter..].starts_with(rule.delimiter) {
                advance_character(&mut offset, &mut column, current);
                advance_character(&mut offset, &mut column, rule.delimiter);
                continue;
            }
            advance_character(&mut offset, &mut column, current);
            closed = true;
            break;
        }
        advance_character(&mut offset, &mut column, current);
    }

    (offset, line, column, closed)
}

fn interpolation_end(source: &str, open_brace: usize) -> Option<usize> {
    let mut offset = open_brace + 1;
    let mut nested_braces = 0usize;

    while offset < source.len() {
        let current = char_at(source, offset)?;
        if current == '"' {
            offset = skip_nested_string(source, offset);
            continue;
        }
        if current == '\'' {
            offset = skip_nested_character(source, offset);
            continue;
        }
        if current == '#' || (current == '/' && source[offset..].starts_with("//")) {
            while offset < source.len() && !matches!(char_at(source, offset), Some('\r' | '\n')) {
                offset += char_at(source, offset)?.len_utf8();
            }
            continue;
        }

        match current {
            '{' => nested_braces = nested_braces.saturating_add(1),
            '}' if nested_braces == 0 => return Some(offset + current.len_utf8()),
            '}' => nested_braces -= 1,
            _ => {}
        }
        offset += current.len_utf8();
    }
    None
}

fn skip_nested_string(source: &str, opening_quote: usize) -> usize {
    let mut offset = opening_quote + 1;
    while offset < source.len() {
        let Some(current) = char_at(source, offset) else {
            return source.len();
        };
        if current == '\\' {
            offset += current.len_utf8();
            if let Some(escaped) = char_at(source, offset) {
                offset += escaped.len_utf8();
            }
        } else if current == '"' {
            return offset + current.len_utf8();
        } else {
            offset += current.len_utf8();
        }
    }
    source.len()
}

fn skip_nested_character(source: &str, opening_quote: usize) -> usize {
    let mut offset = opening_quote + 1;
    while offset < source.len() {
        let Some(current) = char_at(source, offset) else {
            return source.len();
        };
        if matches!(current, '\r' | '\n') {
            return offset;
        }
        offset += current.len_utf8();
        if current == '\'' {
            return offset;
        }
    }
    source.len()
}

fn advance_to_offset(
    source: &str,
    target: usize,
    offset: &mut usize,
    line: &mut usize,
    column: &mut usize,
    line_endings: LineEndingPolicy,
) {
    while *offset < target {
        if let Some(width) = newline_width(source, *offset, line_endings) {
            *offset += width;
            *line += 1;
            *column = 1;
        } else if let Some(current) = char_at(source, *offset) {
            advance_character(offset, column, current);
        } else {
            break;
        }
    }
}

fn line_comment_ends(
    source: &str,
    offset: usize,
    terminator: LineCommentTerminator,
    line_endings: LineEndingPolicy,
) -> bool {
    match terminator {
        LineCommentTerminator::AnyNewline => newline_width(source, offset, line_endings).is_some(),
        LineCommentTerminator::LfOrCrlf => {
            source[offset..].starts_with('\n') || source[offset..].starts_with("\r\n")
        }
        LineCommentTerminator::LfOrCrlfRejectStandaloneCr => {
            source[offset..].starts_with('\r') || source[offset..].starts_with('\n')
        }
        LineCommentTerminator::LfOnly => source[offset..].starts_with('\n'),
    }
}

fn char_at(source: &str, offset: usize) -> Option<char> {
    source.get(offset..)?.chars().next()
}

fn newline_width(source: &str, offset: usize, line_endings: LineEndingPolicy) -> Option<usize> {
    let remaining = source.get(offset..)?;
    match line_endings {
        LineEndingPolicy::Universal if remaining.starts_with("\r\n") => Some(2),
        LineEndingPolicy::Universal
            if remaining.starts_with('\n') || remaining.starts_with('\r') =>
        {
            Some(1)
        }
        LineEndingPolicy::LfOnly if remaining.starts_with('\n') => Some(1),
        _ => None,
    }
}

fn advance_character(offset: &mut usize, column: &mut usize, character: char) {
    *offset += character.len_utf8();
    *column += 1;
}

fn advance_text(offset: &mut usize, column: &mut usize, text: &str) {
    *offset += text.len();
    *column += text.chars().count();
}

fn push_newline(
    source: &str,
    emit: &mut impl FnMut(SourceToken),
    offset: &mut usize,
    line: &mut usize,
    column: &mut usize,
    line_endings: LineEndingPolicy,
) {
    let start = *offset;
    let width = newline_width(source, start, line_endings).expect("caller checked for a newline");
    emit(SourceToken {
        kind: SourceTokenKind::Newline,
        byte_range: start..start + width,
        line: *line,
        column: *column,
    });
    *offset += width;
    *line += 1;
    *column = 1;
}

fn is_word_start(character: char) -> bool {
    character.is_alphabetic() || character == '_'
}

fn is_word_continue(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}
