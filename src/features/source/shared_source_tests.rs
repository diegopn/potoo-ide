use std::cell::Cell;

use super::{
    MaskRules, RecoveryStatus, SourceIndex, mask_range_preserving_positions,
    mask_range_preserving_positions_with_rules, prefix_through_line, recover_parse,
};

#[test]
fn line_prefixes_match_the_universal_index() {
    for source in ["", "a\n", "a\r", "é\r\n界\rx\n🙂", "\r\n\r\n"] {
        let index = SourceIndex::new(source);
        for line in 0..=index.line_count() + 1 {
            let expected = index.line_range(line).map(|range| {
                let remainder = &source[range.end..];
                let ending = if remainder.starts_with("\r\n") {
                    2
                } else if remainder.starts_with(['\r', '\n']) {
                    1
                } else {
                    0
                };
                &source[..range.end + ending]
            });
            assert_eq!(
                prefix_through_line(source, line),
                expected,
                "{source:?}, line {line}"
            );
        }
    }
    assert_eq!(prefix_through_line("x", usize::MAX), None);
}

#[test]
fn source_index_maps_unicode_tabs_crlf_and_eof_without_accepting_invalid_coordinates() {
    let source = "açã\tB\r\nfim";
    let index = SourceIndex::new(source);

    assert_eq!(index.line_column_to_byte(1, 1), Some(0));
    assert_eq!(index.line_column_to_byte(1, 2), Some(1));
    assert_eq!(index.line_column_to_byte(1, 3), Some(3));
    assert_eq!(index.line_column_to_byte(1, 6), Some(7));
    assert_eq!(index.line_column_to_byte(1, 7), None);
    assert_eq!(index.line_column_to_byte(1, 8), None);
    assert_eq!(index.line_column_to_byte(2, 1), Some(9));
    assert_eq!(index.line_column_to_byte(2, 4), Some(source.len()));
    assert_eq!(index.line_column_to_byte(0, 1), None);
    assert_eq!(index.line_column_to_byte(1, 0), None);
    assert_eq!(index.line_column_to_byte(3, 1), None);

    assert_eq!(index.byte_to_line_column(0), Some((1, 1)));
    assert_eq!(index.byte_to_line_column(2), None);
    assert_eq!(index.byte_to_line_column(3), Some((1, 3)));
    assert_eq!(index.byte_to_line_column(7), Some((1, 6)));
    assert_eq!(index.byte_to_line_column(8), Some((1, 6)));
    assert_eq!(index.byte_to_line_column(9), Some((2, 1)));
    assert_eq!(index.byte_to_line_column(source.len()), Some((2, 4)));
    assert_eq!(index.byte_to_line_column(source.len() + 1), None);
}

#[test]
fn source_index_treats_empty_input_and_a_trailing_newline_as_real_lines() {
    let empty = SourceIndex::new("");
    assert_eq!(empty.line_count(), 1);
    assert_eq!(empty.line_text(1), Some(""));
    assert_eq!(empty.line_column_to_byte(1, 1), Some(0));
    assert_eq!(empty.line_column_to_byte(1, 2), None);
    assert_eq!(empty.line_column_to_byte(2, 1), None);
    assert_eq!(empty.byte_to_line_column(0), Some((1, 1)));

    let trailing_newline = SourceIndex::new("a\n");
    assert_eq!(trailing_newline.line_count(), 2);
    assert_eq!(trailing_newline.line_text(2), Some(""));
    assert_eq!(trailing_newline.line_column_to_byte(2, 1), Some(2));
    assert_eq!(trailing_newline.byte_to_line_column(2), Some((2, 1)));

    let carriage_return = SourceIndex::new("a\rb");
    assert_eq!(carriage_return.line_count(), 2);
    assert_eq!(carriage_return.line_text(1), Some("a"));
    assert_eq!(carriage_return.line_text(2), Some("b"));
    assert_eq!(carriage_return.line_column_to_byte(2, 1), Some(2));
    assert_eq!(carriage_return.byte_to_line_column(2), Some((2, 1)));

    let mixed = SourceIndex::new("a\r\nb\rc\n");
    assert_eq!(mixed.line_count(), 4);
    assert_eq!(mixed.line_text(1), Some("a"));
    assert_eq!(mixed.line_text(2), Some("b"));
    assert_eq!(mixed.line_text(3), Some("c"));
    assert_eq!(mixed.line_text(4), Some(""));
}

#[test]
fn lf_only_source_index_counts_carriage_returns_as_columns() {
    let source = "a\r\nb\rc\n";
    let index = SourceIndex::new_lf_only(source);

    assert_eq!(index.line_count(), 3);
    assert_eq!(index.line_text(1), Some("a"));
    assert_eq!(index.line_text(2), Some("b\rc"));
    assert_eq!(index.line_text(3), Some(""));
    assert_eq!(index.line_column_to_byte(1, 1), Some(0));
    assert_eq!(index.line_column_to_byte(1, 2), Some(1));
    assert_eq!(index.line_column_to_byte(1, 3), Some(2));
    assert_eq!(index.line_column_to_byte(1, 4), None);
    assert_eq!(index.line_column_to_byte(2, 1), Some(3));
    assert_eq!(index.line_column_to_byte(2, 3), Some(5));
    assert_eq!(index.byte_to_line_column(1), Some((1, 2)));
    assert_eq!(index.byte_to_line_column(2), Some((1, 3)));
    assert_eq!(index.byte_to_line_column(3), Some((2, 1)));
}

#[test]
fn source_index_can_ignore_a_leading_bom_for_language_coordinates() {
    let source = "\u{feff}ação\r\nfim";
    let index = SourceIndex::new_ignoring_leading_bom(source);

    assert_eq!(index.line_text(1), Some("ação"));
    assert_eq!(index.line_column_to_byte(1, 1), Some(3));
    assert_eq!(index.line_column_to_byte(1, 2), Some(4));
    assert_eq!(index.byte_to_line_column(3), Some((1, 1)));
    assert_eq!(index.line_column_to_byte(2, 1), Some(11));
}

#[test]
fn masking_preserves_newlines_and_source_after_the_selected_range() {
    let source = "áx\r\nruim\nfinal";
    let masked = mask_range_preserving_positions(source, 5..9).unwrap();
    assert_eq!(masked, "áx\r\n    \nfinal");
    assert_eq!(masked.len(), source.len());
    assert_eq!(masked.lines().count(), source.lines().count());
    assert!(mask_range_preserving_positions(source, 1..2).is_none());
    assert!(mask_range_preserving_positions(source, 7..6).is_none());

    let accented_source = "á界 + fim";
    let accented_mask = mask_range_preserving_positions(accented_source, 0..5).unwrap();
    assert_eq!(
        accented_mask.chars().count(),
        accented_source.chars().count()
    );
    let original_suffix_column = SourceIndex::new(accented_source)
        .byte_to_line_column(accented_source.find(" + fim").unwrap())
        .unwrap();
    let masked_suffix_column = SourceIndex::new(&accented_mask)
        .byte_to_line_column(accented_mask.find(" + fim").unwrap())
        .unwrap();
    assert_eq!(masked_suffix_column, original_suffix_column);

    let byte_preserving_mask = mask_range_preserving_positions_with_rules(
        accented_source,
        0..5,
        MaskRules::byte_offsets(Some('\u{00a0}'), Some('\u{3000}')),
    )
    .unwrap();
    assert_eq!(byte_preserving_mask.len(), accented_source.len());
    assert_eq!(
        SourceIndex::new(&byte_preserving_mask).byte_to_line_column(5),
        SourceIndex::new(accented_source).byte_to_line_column(5)
    );
    assert!(
        byte_preserving_mask
            .chars()
            .take(2)
            .all(char::is_whitespace)
    );
    assert!(mask_range_preserving_positions("😀 x", 0..4).is_some());
    assert!(mask_range_preserving_positions("😀 x", 1..2).is_none());
    assert!(
        mask_range_preserving_positions_with_rules(
            "😀 x",
            0..4,
            MaskRules::byte_offsets(Some('\u{00a0}'), Some('\u{3000}')),
        )
        .is_none()
    );

    let g_portugol_mask_rules = MaskRules::byte_offsets(Some('\u{00a0}'), None);
    assert!(
        mask_range_preserving_positions_with_rules(accented_source, 0..2, g_portugol_mask_rules,)
            .is_some()
    );
    assert!(
        mask_range_preserving_positions_with_rules(accented_source, 2..5, g_portugol_mask_rules,)
            .is_none()
    );
}

#[test]
fn recovery_returns_all_discovered_diagnostics_after_a_later_success() {
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Diagnostic(usize, usize, &'static str);

    let parse_calls = Cell::new(0);
    let mask_calls = Cell::new(0);
    let outcome = recover_parse(
        "x",
        |candidate| {
            let calls = parse_calls.get() + 1;
            parse_calls.set(calls);
            if calls == 3 {
                Ok(candidate.to_owned())
            } else {
                Err(vec![Diagnostic(1, calls, "erro")])
            }
        },
        |diagnostic| (diagnostic.0, diagnostic.1),
        |candidate, _, _| {
            mask_calls.set(mask_calls.get() + 1);
            Some(format!("{candidate}#"))
        },
        || false,
    );

    assert_eq!(outcome.status, RecoveryStatus::Complete);
    assert_eq!(outcome.program.as_deref(), Some("x##"));
    assert_eq!(outcome.diagnostics.len(), 2);
    assert_eq!(parse_calls.get(), 3);
    assert_eq!(mask_calls.get(), 2);
}

#[test]
fn masking_preserves_coordinates_for_every_unicode_range() {
    fn reference(
        source: &str,
        range: std::ops::Range<usize>,
        widths: Option<(Option<char>, Option<char>)>,
    ) -> Option<String> {
        if range.start > range.end
            || range.end > source.len()
            || !source.is_char_boundary(range.start)
            || !source.is_char_boundary(range.end)
        {
            return None;
        }
        let mut result = String::new();
        for (offset, character) in source.char_indices() {
            if !range.contains(&offset) || matches!(character, '\n' | '\r' | '\t') {
                result.push(character);
            } else if let Some((two, three)) = widths {
                let replacement = match character.len_utf8() {
                    1 => Some(' '),
                    2 => two,
                    3 => three,
                    _ => None,
                }?;
                if replacement.len_utf8() != character.len_utf8() || !replacement.is_whitespace() {
                    return None;
                }
                result.push(replacement);
            } else {
                result.push(' ');
            }
        }
        Some(result)
    }

    for source in ["", "ação\r\n界\t🙂 fim", "abc\n\r\tdef"] {
        for start in 0..=source.len() + 1 {
            for end in 0..=source.len() + 1 {
                let range = start..end;
                assert_eq!(
                    mask_range_preserving_positions(source, range.clone()),
                    reference(source, range.clone(), None)
                );
                for (two, three) in [
                    (Some('\u{a0}'), Some('\u{3000}')),
                    (Some('\u{a0}'), None),
                    (Some('x'), Some('\u{3000}')),
                ] {
                    assert_eq!(
                        mask_range_preserving_positions_with_rules(
                            source,
                            range.clone(),
                            MaskRules::byte_offsets(two, three)
                        ),
                        reference(source, range.clone(), Some((two, three))),
                    );
                }
            }
        }
    }
}

#[test]
fn recovery_accepts_clean_source_without_masking() {
    let parse_calls = Cell::new(0);
    let outcome = recover_parse(
        "clean",
        |candidate| {
            parse_calls.set(parse_calls.get() + 1);
            Ok::<_, Vec<()>>(candidate.to_owned())
        },
        |_| (1, 1),
        |_, _, _| panic!("clean source must not be masked"),
        || false,
    );

    assert_eq!(outcome.status, RecoveryStatus::Complete);
    assert_eq!(outcome.program.as_deref(), Some("clean"));
    assert!(outcome.diagnostics.is_empty());
    assert_eq!(parse_calls.get(), 1);
}

#[test]
fn recovery_can_succeed_after_exactly_sixty_four_changed_masks() {
    let parse_calls = Cell::new(0);
    let mask_calls = Cell::new(0);
    let outcome = recover_parse(
        "x",
        |candidate| {
            let calls = parse_calls.get() + 1;
            parse_calls.set(calls);
            if calls == 65 {
                Ok(candidate.to_owned())
            } else {
                Err(vec![(calls, 1)])
            }
        },
        |diagnostic| *diagnostic,
        |candidate, _, _| {
            mask_calls.set(mask_calls.get() + 1);
            Some(format!("{candidate}#"))
        },
        || false,
    );

    assert_eq!(outcome.status, RecoveryStatus::Complete);
    assert_eq!(parse_calls.get(), 65);
    assert_eq!(mask_calls.get(), 64);
    assert_eq!(outcome.diagnostics.len(), 64);
}

#[test]
fn recovery_remains_bounded_for_long_sources_with_many_malformed_statements() {
    let mut source = String::with_capacity(16_384);
    for _ in 0..1_024 {
        source.push_str("bad @\n");
    }
    let source_len = source.len();
    let parse_calls = Cell::new(0);
    let mask_calls = Cell::new(0);

    let outcome = recover_parse(
        &source,
        |candidate| {
            parse_calls.set(parse_calls.get() + 1);
            assert_eq!(candidate.len(), source_len);
            let index = SourceIndex::new(candidate);
            let first_malformed_line = (1..=index.line_count())
                .find(|line| {
                    index
                        .line_text(*line)
                        .is_some_and(|text| !text.trim().is_empty())
                })
                .expect("many malformed statements remain");
            Err::<(), _>(vec![(first_malformed_line, 1)])
        },
        |diagnostic| *diagnostic,
        |candidate, line, _| {
            mask_calls.set(mask_calls.get() + 1);
            let index = SourceIndex::new(candidate);
            let start = index.line_column_to_byte(line, 1)?;
            let length = index.line_text(line)?.len();
            mask_range_preserving_positions(candidate, start..start + length)
        },
        || false,
    );

    assert_eq!(outcome.status, RecoveryStatus::LimitReached);
    assert_eq!(parse_calls.get(), 65);
    assert_eq!(mask_calls.get(), 64);
    assert_eq!(outcome.diagnostics.len(), 65);
    assert_eq!(source.len(), source_len);
}

#[test]
fn recovery_reports_stall_cancellation_and_the_exact_mask_limit() {
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Diagnostic(usize, usize);

    let stalled = recover_parse(
        "x",
        |_| Err::<String, _>(vec![Diagnostic(1, 1)]),
        |diagnostic| (diagnostic.0, diagnostic.1),
        |_, _, _| None,
        || false,
    );
    assert_eq!(stalled.status, RecoveryStatus::Stalled);
    assert_eq!(stalled.diagnostics.len(), 1);

    let unchanged = recover_parse(
        "x",
        |_| Err::<String, _>(vec![Diagnostic(1, 1)]),
        |diagnostic| (diagnostic.0, diagnostic.1),
        |candidate, _, _| Some(candidate.to_owned()),
        || false,
    );
    assert_eq!(unchanged.status, RecoveryStatus::Stalled);
    assert_eq!(unchanged.diagnostics.len(), 1);

    let parse_calls = Cell::new(0);
    let cancellation_checks = Cell::new(0);
    let cancelled = recover_parse(
        "x",
        |_| {
            parse_calls.set(parse_calls.get() + 1);
            Err::<String, _>(vec![Diagnostic(1, 1)])
        },
        |diagnostic| (diagnostic.0, diagnostic.1),
        |candidate, _, _| Some(format!("{candidate}#")),
        || {
            let checks = cancellation_checks.get() + 1;
            cancellation_checks.set(checks);
            checks == 2
        },
    );
    assert_eq!(cancelled.status, RecoveryStatus::Cancelled);
    assert_eq!(parse_calls.get(), 1);

    let parse_calls = Cell::new(0);
    let mask_calls = Cell::new(0);
    let limited = recover_parse(
        "x",
        |_| {
            parse_calls.set(parse_calls.get() + 1);
            Err::<String, _>(vec![Diagnostic(1, 1)])
        },
        |diagnostic| (diagnostic.0, diagnostic.1),
        |candidate, _, _| {
            mask_calls.set(mask_calls.get() + 1);
            Some(format!("{candidate}#"))
        },
        || false,
    );
    assert_eq!(limited.status, RecoveryStatus::LimitReached);
    assert_eq!(parse_calls.get(), 65);
    assert_eq!(mask_calls.get(), 64);
    assert_eq!(limited.diagnostics.len(), 65);
}
