use super::structure;

pub(crate) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    structure::mask_diagnostic_statement(source, line, column)
}

pub(crate) fn source_line_code(source: &str, line: usize) -> String {
    (crate::languages::editor::native_source_line!(potoo_portugol_interpreter, Universal))(
        source, line,
    )
}

#[cfg(test)]
pub(crate) fn without_literals_and_comments(source: &str) -> String {
    (crate::languages::editor::native_masked_source!(potoo_portugol_interpreter))(source)
}

pub(crate) fn is_blank_or_line_comment(source: &str, line: usize) -> bool {
    !potoo_portugol_interpreter::editor_unclosed_block_comment_on_line(source, line)
        && source_line_code(source, line).trim().is_empty()
}
