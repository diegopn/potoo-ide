use crate::features::source::mask_range_preserving_positions;
use std::ops::Range;

pub(crate) fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    potoo_portugol_interpreter::statement_range(source, line, column)
}

pub(super) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    let range = potoo_portugol_interpreter::recoverable_statement_range(source, line, column)?;
    mask_range_preserving_positions(source, range)
}

#[cfg(test)]
mod tests {
    use super::{mask_diagnostic_statement, statement_range};
    use potoo_portugol_interpreter::parse;

    #[test]
    fn shared_rules_ignore_braces_and_keywords_inside_strings_and_comments() {
        let source = r#"programa {
 funcao inicio() {
  escreva("} senao { // /*")
  /* } funcao { se */
  @
  escreva("DEPOIS")
 }
}"#;

        let masked = mask_diagnostic_statement(source, 5, 3).expect("the line can be masked");
        assert!(!masked.contains("\n  @\n"));
        assert!(masked.contains("escreva(\"DEPOIS\")"));
        assert!(parse(&masked).is_ok(), "{masked:?}");
    }

    #[test]
    fn shared_rules_reject_unbalanced_expressions_and_unsupported_bare_carriage_returns() {
        let source = "programa {\n funcao inicio() {\n  escreva(\n  @\n }\n}";
        assert!(statement_range(source, 4, 3).is_none());
        assert!(mask_diagnostic_statement(source, 4, 3).is_none());

        let bare_cr = "programa {\r funcao inicio() {\r @\r }\r}";
        assert!(statement_range(bare_cr, 3, 2).is_none());
    }
}
