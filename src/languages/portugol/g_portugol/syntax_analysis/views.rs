use super::structure;

pub(crate) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    structure::mask_diagnostic_statement(source, line, column)
}

pub(crate) fn source_line_code(source: &str, line: usize) -> String {
    (crate::languages::editor::native_source_line!(potoo_gportugol_interpreter, Universal))(
        source, line,
    )
}

#[cfg(test)]
pub(crate) fn without_literals_and_comments(source: &str) -> String {
    (crate::languages::editor::native_masked_source!(potoo_gportugol_interpreter))(source)
}

pub(crate) fn is_blank_or_line_comment(source: &str, line_number: usize) -> bool {
    if unclosed_block_comment(source).is_some_and(|(_, open_line, _)| open_line == line_number) {
        return false;
    }
    source_line_code(source, line_number).trim().is_empty()
}

pub(crate) fn unclosed_block_comment(source: &str) -> Option<(usize, usize, usize)> {
    let start = potoo_gportugol_interpreter::unclosed_block_comment(source)?.start;
    let character_offset = source.get(..start.byte_offset)?.chars().count();
    Some((character_offset, start.line, start.column))
}

#[cfg(test)]
mod tests {
    use super::{is_blank_or_line_comment, source_line_code};

    #[test]
    fn recognizes_comment_only_lines_without_hiding_an_unclosed_comment_warning() {
        let source = "// linha\n/* comentário fechado */\ninício\n/* comentário aberto";
        assert!(is_blank_or_line_comment(source, 1));
        assert!(is_blank_or_line_comment(source, 2));
        assert!(!is_blank_or_line_comment(source, 3));
        assert!(!is_blank_or_line_comment(source, 4));
        assert!(source_line_code(source, 2).trim().is_empty());
        assert!(source_line_code(source, 4).trim().is_empty());
    }
}
