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

fn identifiers(source: &str, _: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    potoo_lse_interpreter::inspect_source(source, &|| false)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|line| line.identifiers)
        .filter(|name| seen.insert(name.to_ascii_lowercase()))
        .collect()
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);

#[cfg(test)]
mod tests {
    use super::*;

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
