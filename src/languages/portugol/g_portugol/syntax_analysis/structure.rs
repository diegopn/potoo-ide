use crate::features::source::{MaskRules, mask_range_preserving_positions_with_rules};
use std::ops::Range;

pub(crate) fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    potoo_gportugol_interpreter::statement_range(source, line, column)
}

pub(super) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    let range = statement_range(source, line, column)?;
    mask_range_preserving_positions_with_rules(
        source,
        range,
        MaskRules::byte_offsets(Some('\u{00a0}'), None),
    )
}

#[cfg(test)]
mod tests {
    use super::{mask_diagnostic_statement, statement_range};
    use crate::features::source::SourceIndex;
    use crate::languages::portugol::g_portugol::syntax_analysis::views;
    use potoo_gportugol_interpreter::parse;

    #[test]
    fn statement_ranges_respect_hyphenated_blocks_comments_literals_and_semicolons() {
        let source = r#"algoritmo teste;
variáveis x: inteiro; fim-variáveis
início
  se verdadeiro então
    imprima("fim-se; ; // literal"); /* ; fim-para */ imprima(1); @; imprima(2);
  fim-se
fim"#;
        let diagnostic =
            parse(source).expect_err("the selected statement has an invalid token")[0].clone();
        let range = statement_range(
            source,
            diagnostic.span.start.line,
            diagnostic.span.start.column,
        )
        .expect("a complete semicolon-delimited statement can be selected");

        assert_eq!(&source[range], "@;");
        let masked = mask_diagnostic_statement(
            source,
            diagnostic.span.start.line,
            diagnostic.span.start.column,
        )
        .expect("the statement can be masked without shifting bytes");
        assert_eq!(masked.len(), source.len());
        assert!(masked.contains("imprima(\"fim-se; ; // literal\")"));
        assert!(parse(&masked).is_ok(), "{masked}");
    }

    #[test]
    fn byte_preserving_mask_uses_only_whitespace_accepted_by_gportugol() {
        let source = "algoritmo teste; início\n  imprima(\"ação\") @; imprima(1);\nfim";
        let diagnostic =
            parse(source).expect_err("the token after the accented literal is invalid")[0].clone();
        let masked = mask_diagnostic_statement(
            source,
            diagnostic.span.start.line,
            diagnostic.span.start.column,
        )
        .expect("NBSP keeps two-byte accents byte-aligned");

        assert_eq!(masked.len(), source.len());
        assert!(masked.contains('\u{00a0}'));
        assert!(
            potoo_gportugol_interpreter::parse_for_editor(&masked).is_ok(),
            "{masked:?}"
        );
        assert_eq!(
            SourceIndex::new(&masked).byte_to_line_column(diagnostic.span.start.byte_offset),
            Some((diagnostic.span.start.line, diagnostic.span.start.column))
        );
    }

    #[test]
    fn selected_line_views_keep_code_and_mask_comments_and_literals() {
        let source =
            "início // comentário\n imprima(\"fim-se\"); /* bloco\n   conteúdo */ imprima(1);\nfim";
        let selected = views::source_line_code(source, 2);
        assert!(selected.contains("\"fim-se\""));
        assert!(!selected.contains("bloco"));
        let after_block_comment = views::source_line_code(source, 3);
        assert!(after_block_comment.contains("imprima(1)"));
        assert!(!after_block_comment.contains("conteúdo"));
    }
}
