use crate::features::source::mask_range_preserving_positions;
use std::ops::Range;

pub(crate) fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    potoo_potigol_interpreter::statement_range(source, line, column)
}

pub(super) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    let range = statement_range(source, line, column)?;
    mask_range_preserving_positions(source, range)
}

#[cfg(test)]
mod tests {
    use super::{mask_diagnostic_statement, statement_range};
    use crate::features::source::SourceIndex;
    use potoo_potigol_interpreter::parse;
    use std::time::{Duration, Instant};

    #[test]
    fn statement_range_selects_a_line_statement_and_preserves_unicode_positions() {
        let source = "escreva \"ação\"\n@\nescreva 2";
        let diagnostic = parse(source)
            .expect_err("the middle statement contains an invalid token")
            .remove(0);
        let range = statement_range(
            source,
            diagnostic.span.start.line,
            diagnostic.span.start.column,
        )
        .expect("the invalid statement has a precise range");
        assert_eq!(&source[range], "@", "{diagnostic:?}");

        let masked = mask_diagnostic_statement(
            source,
            diagnostic.span.start.line,
            diagnostic.span.start.column,
        )
        .expect("the invalid statement can be masked");
        assert_eq!(masked.len(), source.len());
        assert!(parse(&masked).is_ok(), "{masked}");
        assert_eq!(
            SourceIndex::new(&masked).byte_to_line_column(source.find("escreva 2").unwrap()),
            Some((3, 1))
        );
    }

    #[test]
    fn statement_range_keeps_parser_supported_leading_operator_continuations_together() {
        let source = "escreva 1\n+ @\nescreva 2";
        let diagnostic = parse(source)
            .expect_err("the continued expression contains an invalid token")
            .remove(0);
        let range = statement_range(
            source,
            diagnostic.span.start.line,
            diagnostic.span.start.column,
        )
        .expect("the continued expression has a safe statement boundary");
        assert_eq!(&source[range.clone()], "escreva 1\n+ @");

        let masked = mask_diagnostic_statement(
            source,
            diagnostic.span.start.line,
            diagnostic.span.start.column,
        )
        .expect("the complete continued expression can be masked");
        assert!(parse(&masked).is_ok(), "{masked:?}");
    }

    #[test]
    fn long_comment_runs_keep_potigol_continuation_scanning_linear() {
        fn median_scan_time(comment_lines: usize) -> Duration {
            let source = format!(
                "escreva 1\n{}+ @\nescreva 2",
                "# comentário\n".repeat(comment_lines)
            );
            let line = comment_lines + 2;
            let mut samples = Vec::with_capacity(3);
            for _ in 0..3 {
                let started = Instant::now();
                let range =
                    statement_range(&source, line, 3).expect("the continued statement has a range");
                assert!(source[range].starts_with("escreva 1\n"));
                samples.push(started.elapsed());
            }
            samples.sort_unstable();
            samples[1]
        }

        let _ = median_scan_time(1_000);
        let small = median_scan_time(12_000);
        let large = median_scan_time(24_000);

        assert!(
            large < small.saturating_mul(3),
            "doubling the comment run should stay near linear: 12k={small:?}, 24k={large:?}"
        );
    }
}
