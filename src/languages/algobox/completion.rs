use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, collect_identifiers,
};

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
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: super::LANGUAGE_KEYWORDS,
        functions: &[],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    collect_identifiers(
        &crate::languages::support::without_literals_and_comments(source),
        |line, add| {
            let upper = line.to_ascii_uppercase();
            if upper.contains(" EST_DU_TYPE ") || upper.contains(" PREND_LA_VALEUR ") {
                add(line);
            }
            if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
                add(target);
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);
