use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, collect_identifiers,
};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "SI",
        text: "10 SI ⟪cursor⟫ ALORS ALLER EN 30\n20 ALLER EN 40\n30 AFFICHER 'Oui'\n40 TERMINER",
    },
    CompletionSnippet {
        label: "AFFICHER",
        text: "10 AFFICHER ⟪cursor⟫\n20 TERMINER",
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
        &super::views::without_literals_and_comments(source),
        |line, add| {
            let Some(line) = super::views::statement(line) else {
                return;
            };
            if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
                add(target);
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);
