use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "SI",
        text: "SI (⟪cursor⟫) ALORS\nDEBUT_SI\n  \nFIN_SI",
    },
    CompletionSnippet {
        label: "POUR",
        text: "POUR ⟪cursor⟫ ALLANT_DE 1 A 10\nDEBUT_POUR\n  \nFIN_POUR",
    },
    CompletionSnippet {
        label: "AFFICHER",
        text: "AFFICHER ⟪cursor⟫",
    },
    CompletionSnippet {
        label: "SI / SINON",
        text: "SI (VRAI) ALORS\nDEBUT_SI\n  ⟪cursor⟫\nFIN_SI\nSINON\nDEBUT_SINON\n  \nFIN_SINON",
    },
    CompletionSnippet {
        label: "POUR · bloc",
        text: "POUR indice ALLANT_DE 1 A 10\nDEBUT_POUR\n  ⟪cursor⟫\nFIN_POUR",
    },
    CompletionSnippet {
        label: "TANT_QUE · bloc",
        text: "TANT_QUE (FAUX) FAIRE\nDEBUT_TANT_QUE\n  ⟪cursor⟫\nFIN_TANT_QUE",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_algobox_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_algobox_interpreter::BUILTIN_FUNCTIONS,
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_algobox_interpreter::declared_names(source)
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    wrap_selection: true,
    ..CompletionAdapter::new(catalog, identifiers)
};

#[cfg(test)]
mod tests {
    use super::SNIPPETS;

    #[test]
    fn structured_snippets_parse_as_algobox_programs() {
        for snippet in SNIPPETS
            .iter()
            .filter(|snippet| snippet.label.contains(" / ") || snippet.label.contains(" · "))
        {
            let body = snippet.text.replace("⟪cursor⟫", "AFFICHER* 1");
            let source = format!(
                "VARIABLES\nindice EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\n{body}\nFIN_ALGORITHME\n"
            );
            potoo_algobox_interpreter::parse(&source)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", snippet.label));
        }
    }
}
