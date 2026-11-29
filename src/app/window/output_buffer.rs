pub(crate) fn appended_output_suffix(text: &str, displayed_len: usize) -> Option<&str> {
    text.get(displayed_len..)
}

#[cfg(test)]
mod tests {
    use super::appended_output_suffix;

    #[test]
    fn appended_output_suffix_uses_utf8_byte_offsets() {
        assert_eq!(appended_output_suffix("café!", 5), Some("!"));
        assert_eq!(appended_output_suffix("café!", 4), None);
        assert_eq!(appended_output_suffix("café!", 7), None);
    }
}
