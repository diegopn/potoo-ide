// Add host calls at loop and routine entries without changing user output.
// The original program remains the fallback if the transformed source cannot
// be parsed and checked by the same interpreter.
pub(super) fn instrument(source: &str, nonce: u64) -> Option<(String, String)> {
    if source.len() > 256 * 1024 {
        return None;
    }
    let marker = (0..1024)
        .map(|n| format!("__potoo_cancel_checkpoint_{nonce:016x}_{n}__"))
        .find(|marker| !source.contains(marker))?;
    let mut result = String::with_capacity(source.len());
    let mut inserted = false;
    for line in source.lines() {
        result.push_str(line);
        result.push('\n');
        // Comments may immediately follow a keyword, including REPEAT.
        let body = line
            .split_once("//")
            .map_or(line, |(code, _)| code)
            .trim_start();
        let body = ["PUBLIC ", "PRIVATE "]
            .iter()
            .find_map(|prefix| {
                body.get(..prefix.len())
                    .filter(|part| part.eq_ignore_ascii_case(prefix))
                    .map(|_| body[prefix.len()..].trim_start())
            })
            .unwrap_or(body);
        let word = body.split_whitespace().next().unwrap_or("");
        if ["FOR", "WHILE", "REPEAT", "FUNCTION", "PROCEDURE"]
            .iter()
            .any(|keyword| word.eq_ignore_ascii_case(keyword))
        {
            inserted = true;
            result.push_str(&format!("OUTPUT \"{marker}\"\n"));
        }
        if result.len() > 4 * 1024 * 1024 {
            return None;
        }
    }
    inserted.then_some((result, marker))
}

#[cfg(test)]
mod tests {
    use super::instrument;

    #[test]
    fn bounds_source_size_and_avoids_literal_markers() {
        assert!(instrument(&" ".repeat(256 * 1024 + 1), 1).is_none());
        assert!(instrument("OUTPUT 1", 1).is_none());
        let source = "OUTPUT \"__potoo_cancel_checkpoint_0000000000000001_0__\"\nREPEAT// comentário\nUNTIL TRUE";
        let (prepared, marker) = instrument(source, 1).unwrap();
        assert_eq!(marker, "__potoo_cancel_checkpoint_0000000000000001_1__");
        assert!(prepared.contains(&format!("OUTPUT \"{marker}\"")));
    }
}
