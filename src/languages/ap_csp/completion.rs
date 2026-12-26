use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, add_routine, collect_identifiers,
    identifier_at_start,
};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "IF · condition",
        text: "IF (⟪cursor⟫) {\n    \n} ELSE {\n    \n}",
    },
    CompletionSnippet {
        label: "REPEAT · loop",
        text: "REPEAT ⟪cursor⟫ TIMES {\n    \n}",
    },
    CompletionSnippet {
        label: "FOR EACH · loop",
        text: "FOR EACH ⟪cursor⟫ IN items {\n    \n}",
    },
    CompletionSnippet {
        label: "DISPLAY",
        text: "DISPLAY(⟪cursor⟫)",
    },
    CompletionSnippet {
        label: "PROCEDURE",
        text: "PROCEDURE ⟪cursor⟫() {\n    \n}",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: &[
            "DISPLAY",
            "INPUT",
            "RANDOM",
            "LENGTH",
            "APPEND",
            "INSERT",
            "REMOVE",
            "CAN_MOVE",
            "MOVE_FORWARD",
            "ROTATE_LEFT",
            "ROTATE_RIGHT",
            "IF",
            "ELSE",
            "REPEAT",
            "UNTIL",
            "TIMES",
            "FOR",
            "EACH",
            "IN",
            "PROCEDURE",
            "RETURN",
            "TRUE",
            "FALSE",
            "AND",
            "OR",
            "NOT",
            "MOD",
        ],
        functions: &[],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    collect_identifiers(
        &crate::languages::support::without_literals_and_comments(source),
        |line, add| {
            let word = identifier_at_start(line);
            if word.eq_ignore_ascii_case("PROCEDURE") {
                add_routine(&line[word.len()..], add);
            }
            if word.eq_ignore_ascii_case("FOR") {
                let rest = line[word.len()..].trim_start();
                let each = identifier_at_start(rest);
                if each.eq_ignore_ascii_case("EACH") {
                    add(identifier_at_start(&rest[each.len()..]));
                }
            }
            if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
                add(identifier_at_start(target));
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_tracks_list_targets_and_loop_names_without_literal_contents() {
        let source = "items <- [1, 2]\nitems[1] ← 4\nFOR EACH item IN items {\n  DISPLAY(\"fake ← 1\") // hidden ← 2\n}";
        assert_eq!(identifiers(source, 0), ["items", "item"]);
        for command in ["APPEND", "INSERT", "REMOVE", "CAN_MOVE", "MOVE_FORWARD"] {
            assert!(catalog().keywords.contains(&command));
        }
    }
}
