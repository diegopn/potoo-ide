use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, LibraryImportContext,
};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_potigol_interpreter::LANGUAGE_KEYWORDS;

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_potigol_interpreter::COMPLETION_KEYWORDS,
        functions: potoo_potigol_interpreter::BUILTINS,
        snippets: POTIGOL_SNIPPETS,
    }
}

const POTIGOL_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "escreva",
        text: "escreva \"⟪cursor⟫\"",
    },
    CompletionSnippet {
        label: "se · condição",
        text: "se ⟪cursor⟫ então\n  escreva \"sim\"\nsenão\n  escreva \"não\"\nfim",
    },
    CompletionSnippet {
        label: "def · função",
        text: "def nome: Nada\n  ⟪cursor⟫\nfim",
    },
    CompletionSnippet {
        label: "use · biblioteca",
        text: "use \"⟪cursor⟫\"",
    },
];

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    use crate::features::source::recover_parse;

    let recovered = recover_parse(
        source,
        potoo_potigol_interpreter::parse,
        |diagnostic| (diagnostic.span.start.line, diagnostic.span.start.column),
        super::syntax_analysis::views::mask_diagnostic_statement,
        || false,
    );
    recovered
        .program
        .as_ref()
        .map(potoo_potigol_interpreter::editor_identifiers)
        .unwrap_or_default()
}

pub(crate) fn library_import_context(
    chars: &[char],
    cursor: usize,
) -> Option<LibraryImportContext> {
    let source: String = chars.iter().collect();
    let context = potoo_potigol_interpreter::editor_import_context(&source, cursor)?;
    Some(LibraryImportContext {
        detail: "Biblioteca Potigol",
        start: context.start,
        prefix: context.prefix,
        needs_quote: context.needs_quote,
    })
}

pub(crate) fn library_members(source: &str, cursor: usize, owner: &str) -> &'static [&'static str] {
    potoo_potigol_interpreter::editor_jerimum_members(source, cursor, owner)
}

pub(crate) fn libraries() -> &'static [&'static str] {
    potoo_potigol_interpreter::LIBRARIES
}

#[cfg(test)]
#[path = "completion_tests.rs"]
mod tests;

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    library_import_context: Some(library_import_context),
    libraries: Some(libraries),
    library_members: Some(library_members),
    ..CompletionAdapter::new(catalog, declared_identifiers)
};
