use crate::features::source::mask_range_preserving_positions;
use std::ops::Range;

pub(crate) fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    potoo_calango_interpreter::statement_range(source, line, column)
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
    use potoo_calango_interpreter::parse;

    #[test]
    fn statement_range_masks_one_semicolon_statement_and_preserves_later_code() {
        let source = "algoritmo teste;\nprincipal\nse verdadeiro entao\nescreval(\"fimSe; ; // literal\"); /* ; fimPara */ @; escreva(2);\nfimSe\nfimPrincipal";
        let diagnostic = parse(source)
            .expect_err("the selected statement has an invalid token")
            .remove(0);
        let range = statement_range(source, diagnostic.line, diagnostic.column)
            .expect("the semicolon-delimited statement has an unambiguous range");

        assert_eq!(&source[range], "@;");
        let masked = mask_diagnostic_statement(source, diagnostic.line, diagnostic.column)
            .expect("the statement can be masked with parser coordinates intact");
        assert_eq!(masked.len(), source.len());
        assert!(masked.contains("fimSe; ; // literal"));
        assert!(masked.contains("escreva(2);"));
        assert!(parse(&masked).is_ok(), "{masked}");
    }
}
