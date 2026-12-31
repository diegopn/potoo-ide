pub(crate) fn without_literals_and_comments(source: &str) -> String {
    (crate::languages::editor::native_masked_source!(potoo_glossa_interpreter))(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_comments_and_escaped_quotes_without_changing_columns() {
        let source = "ΓΡΑΨΕ 'α!β''γ' ! σχόλιο\n! άλλο\n";
        let masked = without_literals_and_comments(source);
        assert_eq!(masked.chars().count(), source.chars().count());
        assert_eq!(masked.lines().next().unwrap().trim(), "ΓΡΑΨΕ");
        assert!((crate::languages::editor::native_blank_line!(
            potoo_glossa_interpreter,
            Universal
        ))(source, 2));
    }
}
