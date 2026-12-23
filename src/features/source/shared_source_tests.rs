use std::cell::Cell;

use super::{
    LexerConfig, LineCommentTerminator, LineEndingPolicy, MaskRules, QuoteRule, RecoveryStatus,
    SourceIndex, SourceTokenKind, StatementRules, close_open_blocks,
    mask_range_preserving_positions, mask_range_preserving_positions_with_rules, recover_parse,
    statement_range, token_text, tokenize,
};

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
fn tokenizer_skips_comments_and_keeps_escaped_and_doubled_quote_literals_atomic() {
    let source = r#"ação fim-se "fim \"se"; // para
x 'd''e' # enquanto
/* fim
se */ z"#;
    let config = LexerConfig {
        line_comments: &["//", "#"],
        block_comments: &[("/*", "*/")],
        quote_rules: &[
            QuoteRule {
                delimiter: '"',
                escape: Some('\\'),
                doubled_delimiter: false,
                allows_newlines: false,
                allows_escaped_newlines: false,
                allows_carriage_returns: false,
            },
            QuoteRule {
                delimiter: '\'',
                escape: None,
                doubled_delimiter: true,
                allows_newlines: false,
                allows_escaped_newlines: false,
                allows_carriage_returns: false,
            },
        ],
        hyphenated_words: &["fim-se"],
        line_comment_filter: None,
        line_comment_terminator: LineCommentTerminator::AnyNewline,
        line_endings: LineEndingPolicy::Universal,
        bare_cr_advances_line_without_separator: false,
        interpolated_strings: false,
        ignore_leading_bom: false,
    };

    let tokens = tokenize(source, &config);
    let texts = tokens
        .iter()
        .map(|token| token_text(source, token).unwrap())
        .collect::<Vec<_>>();

    assert_eq!(
        texts,
        [
            "ação",
            "fim-se",
            r#""fim \"se""#,
            ";",
            "\n",
            "x",
            "'d''e'",
            "\n",
            "\n",
            "z",
        ]
    );
    assert_eq!(tokens[0].kind, SourceTokenKind::Word);
    assert_eq!(tokens[1].kind, SourceTokenKind::Word);
    assert_eq!(tokens[2].kind, SourceTokenKind::Literal);
    assert_eq!(tokens[6].kind, SourceTokenKind::Literal);
    assert!(
        tokens
            .iter()
            .all(|token| source.is_char_boundary(token.byte_range.start)
                && source.is_char_boundary(token.byte_range.end))
    );
    assert_eq!((tokens[0].line, tokens[0].column), (1, 1));
    assert_eq!((tokens[5].line, tokens[5].column), (2, 1));
    assert_eq!((tokens[9].line, tokens[9].column), (4, 7));
}

#[test]
fn tokenizer_supports_language_specific_comment_and_quote_line_rules() {
    let source = "a\r// comentário\r/*\n@";
    let config = LexerConfig {
        line_comments: &["//"],
        line_comment_filter: None,
        line_comment_terminator: LineCommentTerminator::LfOrCrlf,
        block_comments: &[("/*", "*/")],
        quote_rules: &[QuoteRule {
            delimiter: '\'',
            escape: Some('\\'),
            doubled_delimiter: false,
            allows_newlines: true,
            allows_escaped_newlines: false,
            allows_carriage_returns: false,
        }],
        hyphenated_words: &[],
        line_endings: LineEndingPolicy::Universal,
        bare_cr_advances_line_without_separator: false,
        interpolated_strings: false,
        ignore_leading_bom: false,
    };

    let tokens = tokenize(source, &config);
    let at = tokens
        .iter()
        .find(|token| token.kind == SourceTokenKind::Symbol('@'))
        .expect("the code after the line comment remains tokenized");
    assert_eq!((at.line, at.column), (4, 1));
    let literal_source = "'b\nc' @";
    let literal_tokens = tokenize(literal_source, &config);
    let literal = literal_tokens
        .iter()
        .find(|token| token.kind == SourceTokenKind::Literal)
        .expect("a single-quoted literal may span lines in this dialect");
    assert_eq!(token_text(literal_source, literal), Some("'b\nc'"));
    let after_literal = literal_tokens
        .iter()
        .find(|token| token.kind == SourceTokenKind::Symbol('@'))
        .expect("code after the multiline literal remains tokenized");
    assert_eq!((after_literal.line, after_literal.column), (2, 4));
}

#[test]
fn lf_only_tokenizer_keeps_bare_carriage_returns_inside_the_current_line() {
    let config = LexerConfig {
        line_comments: &["//"],
        line_comment_filter: None,
        line_comment_terminator: LineCommentTerminator::LfOnly,
        line_endings: LineEndingPolicy::LfOnly,
        bare_cr_advances_line_without_separator: false,
        interpolated_strings: false,
        block_comments: &[],
        quote_rules: &[QuoteRule {
            delimiter: '"',
            escape: None,
            doubled_delimiter: false,
            allows_newlines: false,
            allows_escaped_newlines: false,
            allows_carriage_returns: false,
        }],
        hyphenated_words: &[],
        ignore_leading_bom: false,
    };

    let source = "a\r// comentário\rtexto\n@";
    let tokens = tokenize(source, &config);
    let at = tokens
        .iter()
        .find(|token| token.kind == SourceTokenKind::Symbol('@'))
        .expect("code after the LF-terminated comment remains tokenized");
    assert_eq!((at.line, at.column), (2, 1));

    let source = "a\r@";
    let tokens = tokenize(source, &config);
    let at = tokens
        .iter()
        .find(|token| token.kind == SourceTokenKind::Symbol('@'))
        .expect("a bare carriage return is whitespace, not a line ending");
    assert_eq!((at.line, at.column), (1, 3));
}

#[test]
fn statement_range_respects_nested_delimiters_semicolons_and_line_continuations() {
    let source = "first; second(x; y); third\nvalue = a +\n  b\nnext";
    let config = LexerConfig {
        line_comments: &[],
        line_comment_filter: None,
        line_comment_terminator: LineCommentTerminator::AnyNewline,
        block_comments: &[],
        quote_rules: &[],
        hyphenated_words: &[],
        line_endings: LineEndingPolicy::Universal,
        bare_cr_advances_line_without_separator: false,
        interpolated_strings: false,
        ignore_leading_bom: false,
    };
    let tokens = tokenize(source, &config);
    let rules = StatementRules {
        semicolon_separator: true,
        block_pairs: &[],
        root_pairs: &[],
        multiline_continuations: &["+"],
        brace_delimited_blocks: false,
        case_sensitive_keywords: true,
    };

    let second = statement_range(source, &tokens, 1, 8, &rules).unwrap();
    assert_eq!(&source[second], "second(x; y);");
    let continuation = statement_range(source, &tokens, 3, 3, &rules).unwrap();
    assert_eq!(&source[continuation], "value = a +\n  b");
    assert!(statement_range(source, &tokens, 8, 1, &rules).is_none());

    let adjacent_source = "a;@;z";
    let adjacent_tokens = tokenize(adjacent_source, &config);
    let adjacent = statement_range(adjacent_source, &adjacent_tokens, 1, 3, &rules).unwrap();
    assert_eq!(&adjacent_source[adjacent], "@;");

    let ambiguous_source = "first(\n  unfinished";
    let ambiguous_tokens = tokenize(ambiguous_source, &config);
    assert!(statement_range(ambiguous_source, &ambiguous_tokens, 2, 3, &rules).is_none());
}

#[test]
fn statement_range_includes_a_diagnostic_at_the_statement_end_column() {
    let source = "x <-";
    let config = LexerConfig {
        line_comments: &[],
        line_comment_filter: None,
        line_comment_terminator: LineCommentTerminator::AnyNewline,
        block_comments: &[],
        quote_rules: &[],
        hyphenated_words: &[],
        line_endings: LineEndingPolicy::Universal,
        bare_cr_advances_line_without_separator: false,
        interpolated_strings: false,
        ignore_leading_bom: false,
    };
    let tokens = tokenize(source, &config);
    let rules = StatementRules {
        semicolon_separator: false,
        block_pairs: &[],
        root_pairs: &[],
        multiline_continuations: &[],
        brace_delimited_blocks: false,
        case_sensitive_keywords: false,
    };

    let range = statement_range(source, &tokens, 1, 5, &rules)
        .expect("the parser can locate a missing expression at end of line");
    assert_eq!(&source[range], "x <-");
}

#[test]
fn statement_range_selects_one_statement_inside_nested_blocks() {
    let source = "if outer then\n  if inner then\n    broken @; after\n  end if\nend if";
    let config = LexerConfig {
        line_comments: &[],
        line_comment_filter: None,
        line_comment_terminator: LineCommentTerminator::AnyNewline,
        block_comments: &[],
        quote_rules: &[],
        hyphenated_words: &[],
        line_endings: LineEndingPolicy::Universal,
        bare_cr_advances_line_without_separator: false,
        interpolated_strings: false,
        ignore_leading_bom: false,
    };
    let tokens = tokenize(source, &config);
    let rules = StatementRules {
        semicolon_separator: true,
        block_pairs: &[("if then", "end if")],
        root_pairs: &[],
        multiline_continuations: &[],
        brace_delimited_blocks: false,
        case_sensitive_keywords: true,
    };

    let broken = statement_range(source, &tokens, 3, 5, &rules).unwrap();
    assert_eq!(&source[broken], "broken @;");
}

#[test]
fn close_open_blocks_closes_nested_word_and_brace_scopes_in_order() {
    let source = "program begin\n  if then\n    work()";
    let config = LexerConfig {
        line_comments: &[],
        line_comment_filter: None,
        line_comment_terminator: LineCommentTerminator::AnyNewline,
        block_comments: &[],
        quote_rules: &[],
        hyphenated_words: &[],
        line_endings: LineEndingPolicy::Universal,
        bare_cr_advances_line_without_separator: false,
        interpolated_strings: false,
        ignore_leading_bom: false,
    };
    let tokens = tokenize(source, &config);
    let rules = StatementRules {
        semicolon_separator: false,
        block_pairs: &[("if then", "end if")],
        root_pairs: &[("program begin", "end program")],
        multiline_continuations: &[],
        brace_delimited_blocks: false,
        case_sensitive_keywords: true,
    };

    assert_eq!(
        close_open_blocks(source, &tokens, &rules).as_deref(),
        Some("program begin\n  if then\n    work()\nend if\nend program")
    );

    let braced_source = "program\n{\n  if then\n    work()";
    let braced_tokens = tokenize(braced_source, &config);
    let braced_rules = StatementRules {
        semicolon_separator: false,
        block_pairs: &[("if then", "end if")],
        root_pairs: &[("program", "end program")],
        multiline_continuations: &[],
        brace_delimited_blocks: true,
        case_sensitive_keywords: true,
    };
    assert_eq!(
        close_open_blocks(braced_source, &braced_tokens, &braced_rules).as_deref(),
        Some("program\n{\n  if then\n    work()\nend if\n}\nend program")
    );

    let overlapping_source = "while do\n  work\nend if";
    let overlapping_tokens = tokenize(overlapping_source, &config);
    let overlapping_rules = StatementRules {
        semicolon_separator: false,
        block_pairs: &[("if then", "end"), ("while do", "end if")],
        root_pairs: &[],
        multiline_continuations: &[],
        brace_delimited_blocks: false,
        case_sensitive_keywords: true,
    };
    assert_eq!(
        close_open_blocks(overlapping_source, &overlapping_tokens, &overlapping_rules).as_deref(),
        Some(overlapping_source)
    );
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
