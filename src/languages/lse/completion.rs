use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "SI",
        text: "10 SI ⟪cursor⟫ ALORS ALLER EN 30\n20 ALLER EN 40\n30 AFFICHER 'Oui'\n40 TERMINER",
    },
    CompletionSnippet {
        label: "AFFICHER",
        text: "10 AFFICHER ⟪cursor⟫\n20 TERMINER",
    },
    CompletionSnippet {
        label: "LIRE",
        text: "10 LIRE ⟪cursor⟫X\n20 AFFICHER X\n30 TERMINER",
    },
    CompletionSnippet {
        label: "FAIRE",
        text: "10 FAIRE 30 POUR ⟪cursor⟫I <- 1 PAS 1 JUSQUA 10\n20 AFFICHER I\n30 I <- I\n40 TERMINER",
    },
    CompletionSnippet {
        label: "PROCEDURE",
        text: "10 X <- &⟪cursor⟫DBL(2)\n20 AFFICHER X\n30 TERMINER\n100 PROCEDURE &DBL(N) LOCAL N\n110 RESULTAT N * 2\n120 RETOUR",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_lse_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_lse_interpreter::BUILTIN_FUNCTIONS,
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
    let lines = potoo_lse_interpreter::inspect_source(source, cancelled)?;
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    for line in lines {
        if cancelled() {
            return None;
        }
        for name in line.identifiers {
            if seen.insert(name.to_ascii_lowercase()) {
                names.push(name);
            }
        }
    }
    (!cancelled()).then_some(names)
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    cancellable_identifiers: Some(cancellable_identifiers),
    ..CompletionAdapter::new(catalog, identifiers)
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_completion_returns_no_identifiers() {
        assert!(cancellable_identifiers("", 0, &|| true).is_none());
    }

    #[test]
    fn snippets_parse_as_numbered_programs() {
        for snippet in SNIPPETS {
            let replacement = match snippet.label {
                "SI" => "X = 1",
                "AFFICHER" => "1",
                _ => "",
            };
            let source = snippet.text.replace("⟪cursor⟫", replacement);
            potoo_lse_interpreter::parse(&source)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", snippet.label));
        }
    }
}
