use super::{SourceIndex, SourceToken, SourceTokenKind, token_text};
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
pub(crate) struct StatementRules<'a> {
    pub(crate) semicolon_separator: bool,
    pub(crate) block_pairs: &'a [(&'a str, &'a str)],
    pub(crate) root_pairs: &'a [(&'a str, &'a str)],
    pub(crate) multiline_continuations: &'a [&'a str],
    pub(crate) brace_delimited_blocks: bool,
    pub(crate) case_sensitive_keywords: bool,
}

pub(crate) fn statement_range(
    source: &str,
    tokens: &[SourceToken],
    line: usize,
    column: usize,
    rules: &StatementRules<'_>,
) -> Option<Range<usize>> {
    let index = SourceIndex::new(source);
    statement_range_with_index(source, tokens, line, column, rules, &index)
}

pub(crate) fn statement_range_with_index(
    source: &str,
    tokens: &[SourceToken],
    line: usize,
    column: usize,
    rules: &StatementRules<'_>,
    index: &SourceIndex<'_>,
) -> Option<Range<usize>> {
    statement_range_with_next_line_continuations(source, tokens, line, column, rules, &[], index)
}

pub(crate) fn statement_range_with_next_line_continuations(
    source: &str,
    tokens: &[SourceToken],
    line: usize,
    column: usize,
    rules: &StatementRules<'_>,
    next_line_continuations: &[&str],
    index: &SourceIndex<'_>,
) -> Option<Range<usize>> {
    let target = index.line_column_to_byte(line, column)?;
    let mut ranges = Vec::new();
    let mut statement_start = None;
    let mut statement_end = 0;
    let (mut parentheses, mut brackets, mut braces) = (0usize, 0usize, 0usize);
    let mut previous: Option<&SourceToken> = None;
    let mut next_non_newline = vec![None; tokens.len()];
    let mut next_token = None;
    for token_index in (0..tokens.len()).rev() {
        next_non_newline[token_index] = next_token;
        if tokens[token_index].kind != SourceTokenKind::Newline {
            next_token = Some(token_index);
        }
    }

    for (token_index, token) in tokens.iter().enumerate() {
        if token.kind == SourceTokenKind::Newline {
            let next_token = next_non_newline[token_index].and_then(|next| tokens.get(next));
            let continued = parentheses > 0
                || brackets > 0
                || (!rules.brace_delimited_blocks && braces > 0)
                || previous.is_some_and(|previous| {
                    token_text(source, previous).is_some_and(|text| {
                        rules
                            .multiline_continuations
                            .iter()
                            .any(|continuation| keyword_matches(text, continuation, rules))
                    })
                })
                || next_token.is_some_and(|next| {
                    token_text(source, next).is_some_and(|text| {
                        next_line_continuations
                            .iter()
                            .any(|continuation| keyword_matches(text, continuation, rules))
                    })
                });
            if !continued && let Some(start) = statement_start.take() {
                ranges.push(start..statement_end);
            }
            previous = None;
            continue;
        }

        statement_start.get_or_insert(token.byte_range.start);
        match token.kind {
            SourceTokenKind::Symbol('(') => parentheses += 1,
            SourceTokenKind::Symbol(')') => parentheses = parentheses.saturating_sub(1),
            SourceTokenKind::Symbol('[') => brackets += 1,
            SourceTokenKind::Symbol(']') => brackets = brackets.saturating_sub(1),
            SourceTokenKind::Symbol('{') if !rules.brace_delimited_blocks => braces += 1,
            SourceTokenKind::Symbol('}') if !rules.brace_delimited_blocks => {
                braces = braces.saturating_sub(1);
            }
            _ => {}
        }
        statement_end = token.byte_range.end;

        if rules.semicolon_separator
            && token.kind == SourceTokenKind::Symbol(';')
            && parentheses == 0
            && brackets == 0
            && (rules.brace_delimited_blocks || braces == 0)
        {
            if let Some(start) = statement_start.take() {
                ranges.push(start..statement_end);
            }
            previous = None;
        } else {
            previous = Some(token);
        }
    }

    if parentheses > 0 || brackets > 0 || (!rules.brace_delimited_blocks && braces > 0) {
        return None;
    }
    if let Some(start) = statement_start {
        ranges.push(start..statement_end);
    }

    select_statement_range(&ranges, target, line, index)
}

fn select_statement_range(
    ranges: &[Range<usize>],
    target: usize,
    line: usize,
    index: &SourceIndex<'_>,
) -> Option<Range<usize>> {
    ranges
        .iter()
        .find(|range| range.start <= target && target < range.end)
        .cloned()
        .or_else(|| {
            ranges
                .iter()
                .find(|range| {
                    range.end == target
                        && index
                            .byte_to_line_column(range.end)
                            .is_some_and(|(end_line, _)| end_line == line)
                })
                .cloned()
        })
        .or_else(|| {
            ranges
                .iter()
                .find(|range| {
                    index
                        .byte_to_line_column(range.start)
                        .is_some_and(|(start_line, _)| start_line == line && target < range.start)
                })
                .cloned()
        })
        .or_else(|| {
            ranges
                .iter()
                .rev()
                .find(|range| {
                    index
                        .byte_to_line_column(range.end)
                        .is_some_and(|(end_line, _)| end_line == line && target > range.end)
                })
                .cloned()
        })
}

fn keyword_matches(left: &str, right: &str, rules: &StatementRules<'_>) -> bool {
    if rules.case_sensitive_keywords {
        left == right
    } else {
        left.to_lowercase() == right.to_lowercase()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExpectedCloser<'a> {
    Words(&'a str),
    Brace,
}

#[derive(Clone, Copy, Debug)]
enum StructuralToken<'a> {
    Word(&'a str),
    BraceOpen,
    BraceClose,
}

pub(crate) fn close_open_blocks(
    source: &str,
    tokens: &[SourceToken],
    rules: &StatementRules<'_>,
) -> Option<String> {
    let structural = tokens
        .iter()
        .filter_map(|token| match token.kind {
            SourceTokenKind::Word => token_text(source, token).map(StructuralToken::Word),
            SourceTokenKind::Symbol('{') if rules.brace_delimited_blocks => {
                Some(StructuralToken::BraceOpen)
            }
            SourceTokenKind::Symbol('}') if rules.brace_delimited_blocks => {
                Some(StructuralToken::BraceClose)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut stack = Vec::<ExpectedCloser<'_>>::new();
    let pairs = rules
        .block_pairs
        .iter()
        .chain(rules.root_pairs.iter())
        .copied()
        .collect::<Vec<_>>();

    let mut cursor = 0;
    while cursor < structural.len() {
        match structural[cursor] {
            StructuralToken::BraceOpen => {
                stack.push(ExpectedCloser::Brace);
                cursor += 1;
            }
            StructuralToken::BraceClose => {
                if stack.pop() != Some(ExpectedCloser::Brace) {
                    return None;
                }
                cursor += 1;
            }
            StructuralToken::Word(_) => {
                if let Some((closer, consumed)) = pairs
                    .iter()
                    .filter_map(|closer| {
                        let parts = phrase_parts(closer.1);
                        phrase_matches(&structural, cursor, &parts, rules)
                            .then_some((closer.1, parts.len()))
                    })
                    .max_by_key(|(_, consumed)| *consumed)
                {
                    if stack.last().copied() != Some(ExpectedCloser::Words(closer)) {
                        return None;
                    }
                    stack.pop();
                    cursor += consumed;
                    continue;
                }

                if let Some((closer, opener_length)) = pairs
                    .iter()
                    .filter_map(|(opener, closer)| {
                        let parts = phrase_parts(opener);
                        phrase_matches(&structural, cursor, &parts, rules)
                            .then_some((*closer, parts.len()))
                    })
                    .max_by_key(|(_, opener_length)| *opener_length)
                {
                    stack.push(ExpectedCloser::Words(closer));
                    cursor += opener_length;
                    continue;
                }
                cursor += 1;
            }
        }
    }

    if stack.is_empty() {
        return Some(source.to_owned());
    }

    let mut completed = source.to_owned();
    for closer in stack.iter().rev() {
        if !completed.ends_with('\n') && !completed.ends_with('\r') {
            completed.push('\n');
        }
        match closer {
            ExpectedCloser::Words(words) => completed.push_str(words),
            ExpectedCloser::Brace => completed.push('}'),
        }
    }
    Some(completed)
}

fn phrase_parts(phrase: &str) -> Vec<String> {
    phrase.split_whitespace().map(str::to_owned).collect()
}

fn phrase_matches(
    tokens: &[StructuralToken<'_>],
    cursor: usize,
    phrase: &[String],
    rules: &StatementRules<'_>,
) -> bool {
    !phrase.is_empty()
        && tokens
            .get(cursor..cursor.saturating_add(phrase.len()))
            .is_some_and(|sequence| {
                sequence.iter().zip(phrase).all(|(token, expected)| {
                    matches!(token, StructuralToken::Word(actual) if keyword_matches(actual, expected, rules))
                })
            })
}
