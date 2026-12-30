use super::structure;

#[cfg(test)]
pub(crate) fn without_literals_and_comments(source: &str) -> String {
    (crate::languages::editor::native_masked_source!(potoo_potigol_interpreter))(source)
}

pub(crate) fn is_blank_or_line_comment(source: &str, line: usize) -> bool {
    !potoo_potigol_interpreter::editor_unterminated_comment_on_line(source, line)
        && source_line_code(source, line).trim().is_empty()
}

pub(crate) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    structure::mask_diagnostic_statement(source, line, column)
}

pub(crate) fn source_line_code(source: &str, line: usize) -> String {
    (crate::languages::editor::native_source_line!(potoo_potigol_interpreter, Universal))(
        source, line,
    )
}

#[cfg(test)]
mod tests {
    use super::{is_blank_or_line_comment, source_line_code, without_literals_and_comments};

    #[test]
    fn hash_comments_are_hidden_but_block_comment_markers_remain_code() {
        let source = "# comentário\nescreva \"# literal\"\n/* não é comentário */";
        assert!(is_blank_or_line_comment(source, 1));
        assert!(source_line_code(source, 2).contains("# literal"));
        assert_eq!(source_line_code(source, 3).trim(), "/* não é comentário */");
        assert!(without_literals_and_comments(source).contains("/* não é comentário */"));
    }

    #[test]
    fn unterminated_hash_comment_remains_selectable_as_an_error() {
        assert!(!is_blank_or_line_comment("# comentário", 1));
        assert!(is_blank_or_line_comment("# comentário\r\n", 1));
        assert!(!is_blank_or_line_comment("# comentário\r", 1));
        assert!(!is_blank_or_line_comment("# comentário\r@\n", 1));
    }
}
