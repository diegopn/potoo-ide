use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, collect_identifiers,
};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "IF",
        text: "IF ⟪cursor⟫ THEN\n  \nELSE\n  \nENDIF",
    },
    CompletionSnippet {
        label: "FOR",
        text: "FOR ⟪cursor⟫ <- 1 TO 10\n  \nNEXT",
    },
    CompletionSnippet {
        label: "DECLARE",
        text: "DECLARE ⟪cursor⟫ : INTEGER",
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
            if line
                .get(..8)
                .is_some_and(|w| w.eq_ignore_ascii_case("DECLARE "))
                && let Some((name, _)) = line[8..].split_once(':')
            {
                add(name);
            }
            if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
                add(target);
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);
