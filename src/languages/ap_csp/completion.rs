use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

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
        keywords: potoo_ap_csp_pseudocode_interpreter::LANGUAGE_KEYWORDS,
        functions: &[],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_ap_csp_pseudocode_interpreter::inspect_source(source, &|| false)
        .map(|inspection| inspection.identifiers)
        .unwrap_or_default()
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_tracks_list_targets_and_loop_names_without_literal_contents() {
        let source = "items <- [1, 2]\nitems[1] ← 4\nFOR EACH item IN items {\n  DISPLAY(\"fake ← 1\") // hidden ← 2\n}";
        assert_eq!(identifiers(source, 0), ["item", "items"]);
        for command in ["APPEND", "INSERT", "REMOVE", "CAN_MOVE", "MOVE_FORWARD"] {
            assert!(catalog().keywords.contains(&command));
        }
    }
}
