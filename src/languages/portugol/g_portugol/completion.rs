use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_gportugol_interpreter::LANGUAGE_KEYWORDS;

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_gportugol_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_gportugol_interpreter::BUILTIN_FUNCTIONS,
        snippets: GPORTUGOL_SNIPPETS,
    }
}

const GPORTUGOL_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "algoritmo · estrutura inicial",
        text: "algoritmo exemplo;\ninício\n  imprima(\"⟪cursor⟫\");\nfim",
    },
    CompletionSnippet {
        label: "se · condição",
        text: "se ⟪cursor⟫ então\n  \nsenão\n  \nfim-se",
    },
    CompletionSnippet {
        label: "enquanto · laço",
        text: "enquanto ⟪cursor⟫ faça\n  \nfim-enquanto",
    },
    CompletionSnippet {
        label: "imprima",
        text: "imprima(\"⟪cursor⟫\");",
    },
];

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_gportugol_interpreter::editor_declared_identifiers(source)
}

pub(crate) static ADAPTER: CompletionAdapter =
    CompletionAdapter::new(catalog, declared_identifiers);
