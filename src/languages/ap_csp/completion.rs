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

fn identifiers(source: &str, cursor: usize) -> Vec<String> {
    cancellable_identifiers(source, cursor, &|| false).unwrap_or_default()
}

fn cancellable_identifiers(
    source: &str,
    _: usize,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<String>> {
    let identifiers = potoo_ap_csp_pseudocode_interpreter::inspect_source(source, cancelled)
        .map(|inspection| inspection.identifiers)
        .unwrap_or_default();
    (!cancelled()).then_some(identifiers)
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    cancellable_identifiers: Some(cancellable_identifiers),
    ..CompletionAdapter::new(catalog, identifiers)
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_source_keeps_completion_available() {
        for source in ["PROCEDURE", "IF (", "}"] {
            let expected = potoo_ap_csp_pseudocode_interpreter::inspect_source(source, &|| false)
                .map(|inspection| inspection.identifiers)
                .unwrap_or_default();
            assert_eq!(
                cancellable_identifiers(source, 0, &|| false),
                Some(expected)
            );
        }
    }

    #[test]
    fn cancelled_completion_returns_no_identifiers() {
        assert!(cancellable_identifiers("", 0, &|| true).is_none());
    }

    #[test]
    fn completion_tracks_list_targets_and_loop_names_without_literal_contents() {
        let source = "items <- [1, 2]\nitems[1] ← 4\nFOR EACH item IN items {\n  DISPLAY(\"fake ← 1\") // hidden ← 2\n}";
        assert_eq!(identifiers(source, 0), ["item", "items"]);
        for command in ["APPEND", "INSERT", "REMOVE", "CAN_MOVE", "MOVE_FORWARD"] {
            assert!(catalog().keywords.contains(&command));
        }
    }
}
