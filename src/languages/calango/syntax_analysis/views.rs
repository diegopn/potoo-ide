use super::structure;

pub(crate) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    structure::mask_diagnostic_statement(source, line, column)
}

pub(crate) fn source_line_code(source: &str, line: usize) -> String {
    (crate::languages::editor::native_source_line!(potoo_calango_interpreter, LfOnly))(source, line)
}

#[cfg(test)]
pub(crate) fn without_literals_and_comments(source: &str) -> String {
    (crate::languages::editor::native_masked_source!(potoo_calango_interpreter))(source)
}

pub(crate) fn is_blank_or_line_comment(source: &str, line: usize) -> bool {
    potoo_calango_interpreter::editor_unclosed_comment_line(source) != Some(line)
        && source_line_code(source, line).trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::{is_blank_or_line_comment, source_line_code};

    #[test]
    fn line_views_follow_lf_only_comments_without_truncating_escaped_literals() {
        let source = "principal\r  escreval(\"ação \\\"// literal\\\"\"); // comentário\r ainda comentário\n@";

        let first_line = source_line_code(source, 1);
        assert!(first_line.contains("ação"), "{first_line:?}");
        assert!(first_line.contains("// literal"), "{first_line:?}");
        assert!(!first_line.contains("comentário"), "{first_line:?}");
        assert_eq!(source_line_code(source, 2), "@");
        assert!(is_blank_or_line_comment(source, 1) == false);
        assert!(is_blank_or_line_comment(
            "// comentário\r ainda comentário\n",
            1
        ));
    }

    #[test]
    fn unclosed_block_comment_keeps_its_diagnostic_line_selectable() {
        let source = "algoritmo aula;\nprincipal\n/* comentário aberto\nfimPrincipal";

        assert_eq!(
            potoo_calango_interpreter::editor_unclosed_comment_line(source),
            Some(3)
        );
        assert!(!is_blank_or_line_comment(source, 3));
        assert!(is_blank_or_line_comment(source, 4));
    }
}
