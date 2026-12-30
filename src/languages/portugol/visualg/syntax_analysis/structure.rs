use crate::features::source::mask_range_preserving_positions;
use std::ops::Range;

pub(crate) fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    potoo_visualg_interpreter::statement_range(source, line, column)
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
    use super::statement_range;
    use potoo_visualg_interpreter::parse;

    #[test]
    fn visualg_statement_range_keeps_a_multiline_expression_together() {
        let source = "algoritmo \"linhas\"\ninicio\nescreval(\n  1 +\n  @\n  2\n)\nfimalgoritmo";
        let diagnostic = parse(source)
            .expect_err("the parser reports the newline that interrupts this expression")
            .remove(0);
        let range = statement_range(source, diagnostic.line, diagnostic.column)
            .expect("balanced parentheses define one source statement range");

        assert_eq!(&source[range], "escreval(\n  1 +\n  @\n  2\n)");
    }
}
