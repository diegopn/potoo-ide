use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MaskRules {
    position_policy: MaskPositionPolicy,
    two_byte_whitespace: Option<char>,
    three_byte_whitespace: Option<char>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MaskPositionPolicy {
    SourceColumns,
    ByteOffsets,
}

impl MaskRules {
    /// Use only when the parser reports Unicode-scalar columns.
    pub(crate) const SOURCE_COLUMNS: Self = Self {
        position_policy: MaskPositionPolicy::SourceColumns,
        two_byte_whitespace: None,
        three_byte_whitespace: None,
    };

    /// Replacement characters must be accepted by the selected parser's lexer.
    pub(crate) const fn byte_offsets(
        two_byte_whitespace: Option<char>,
        three_byte_whitespace: Option<char>,
    ) -> Self {
        Self {
            position_policy: MaskPositionPolicy::ByteOffsets,
            two_byte_whitespace,
            three_byte_whitespace,
        }
    }
}

/// Replaces a range with ASCII whitespace while preserving source line and scalar columns.
/// Byte offsets can change; use the configured variant when byte spans must stay stable.
pub(crate) fn mask_range_preserving_positions(source: &str, range: Range<usize>) -> Option<String> {
    mask_range_preserving_positions_with_rules(source, range, MaskRules::SOURCE_COLUMNS)
}

/// Applies configured replacements without assuming that Unicode whitespace is universal.
pub(crate) fn mask_range_preserving_positions_with_rules(
    source: &str,
    range: Range<usize>,
    rules: MaskRules,
) -> Option<String> {
    if range.start > range.end
        || range.end > source.len()
        || !source.is_char_boundary(range.start)
        || !source.is_char_boundary(range.end)
    {
        return None;
    }

    let mut masked = String::with_capacity(source.len());
    for (offset, character) in source.char_indices() {
        if range.contains(&offset) {
            if matches!(character, '\n' | '\r' | '\t') {
                masked.push(character);
            } else if rules.position_policy == MaskPositionPolicy::SourceColumns {
                masked.push(' ');
            } else {
                let replacement = match character.len_utf8() {
                    1 => Some(' '),
                    2 => rules.two_byte_whitespace,
                    3 => rules.three_byte_whitespace,
                    _ => None,
                }?;
                if replacement.len_utf8() != character.len_utf8() || !replacement.is_whitespace() {
                    return None;
                }
                masked.push(replacement);
            }
        } else {
            masked.push(character);
        }
    }
    Some(masked)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecoveryStatus {
    Complete,
    Stalled,
    LimitReached,
    Cancelled,
}

pub(crate) struct RecoveryOutcome<P, D> {
    pub(crate) program: Option<P>,
    pub(crate) diagnostics: Vec<D>,
    pub(crate) status: RecoveryStatus,
}

const MAX_RECOVERY_MASKS: usize = 64;

pub(crate) fn recover_parse<P, D>(
    source: &str,
    mut parse: impl FnMut(&str) -> Result<P, Vec<D>>,
    diagnostic_position: impl Fn(&D) -> (usize, usize),
    mut mask: impl FnMut(&str, usize, usize) -> Option<String>,
    is_cancelled: impl Fn() -> bool,
) -> RecoveryOutcome<P, D> {
    let mut candidate = std::borrow::Cow::Borrowed(source);
    let mut diagnostics = Vec::new();
    let mut masks = 0;

    loop {
        if is_cancelled() {
            return RecoveryOutcome {
                program: None,
                diagnostics,
                status: RecoveryStatus::Cancelled,
            };
        }

        match parse(&candidate) {
            Ok(program) => {
                return RecoveryOutcome {
                    program: Some(program),
                    diagnostics,
                    status: RecoveryStatus::Complete,
                };
            }
            Err(parse_diagnostics) => {
                let Some(diagnostic) = parse_diagnostics.into_iter().next() else {
                    return RecoveryOutcome {
                        program: None,
                        diagnostics,
                        status: RecoveryStatus::Stalled,
                    };
                };
                let (line, column) = diagnostic_position(&diagnostic);
                diagnostics.push(diagnostic);

                if masks == MAX_RECOVERY_MASKS {
                    return RecoveryOutcome {
                        program: None,
                        diagnostics,
                        status: RecoveryStatus::LimitReached,
                    };
                }

                let Some(recovered) = mask(&candidate, line, column) else {
                    return RecoveryOutcome {
                        program: None,
                        diagnostics,
                        status: RecoveryStatus::Stalled,
                    };
                };
                if recovered == candidate.as_ref() {
                    return RecoveryOutcome {
                        program: None,
                        diagnostics,
                        status: RecoveryStatus::Stalled,
                    };
                }
                candidate = std::borrow::Cow::Owned(recovered);
                masks += 1;
            }
        }
    }
}
