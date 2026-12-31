use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "si · condición",
        text: "si ⟪cursor⟫ {\n    \n}\nsino {\n    \n}",
    },
    CompletionSnippet {
        label: "mientras · ciclo",
        text: "mientras ⟪cursor⟫ {\n    \n}",
    },
    CompletionSnippet {
        label: "imprimir",
        text: "imprimir(⟪cursor⟫)",
    },
    CompletionSnippet {
        label: "leer",
        text: "leer(⟪cursor⟫)",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_sl_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_sl_interpreter::BUILTIN_FUNCTIONS,
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_sl_interpreter::declared_names_in_partial_source(source)
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);
