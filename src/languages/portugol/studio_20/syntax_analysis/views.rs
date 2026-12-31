use super::structure;
use crate::features::source::prefix_through_line;

pub(crate) fn mask_diagnostic_statement(
    source: &str,
    line: usize,
    column: usize,
) -> Option<String> {
    structure::mask_diagnostic_statement(source, line, column)
}

pub(crate) fn source_line_code(source: &str, line: usize) -> String {
    let Some(source) = prefix_through_line(source, line) else {
        return String::new();
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::source::SourceIndex;

    #[test]
    fn line_views_match_the_full_interpreter_regions() {
        for source in [
            "programa {\n funcao inicio() {\n  escreva(\"ação // literal\") // comentário\r\n }\n}",
            "/* comentário\n continua */ escreva(1)\n// fim",
            "escreva(\"texto\n// dentro\nfim\") /* fora */\n",
            "// comentário\r\nescreva(1)\r// fim",
            "/* comentário sem fechamento\ncontinua",
            "",
        ] {
            let index = SourceIndex::new(source);
            for line in 0..=index.line_count() + 1 {
                let full = (crate::languages::editor::native_source_line!(
                    potoo_portugol_interpreter,
                    Universal
                ))(source, line);
                assert_eq!(
                    source_line_code(source, line),
                    full,
                    "{source:?}, line {line}"
                );
            }
        }
    }
}
