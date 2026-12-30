use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, LibraryImportContext,
};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_portugol_interpreter::LANGUAGE_KEYWORDS;

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_portugol_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_portugol_interpreter::BUILTIN_FUNCTIONS,
        snippets: PORTUGOL_SNIPPETS,
    }
}

const PORTUGOL_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "programa · estrutura inicial",
        text: "programa {\n  funcao inicio() {\n    escreva(\"⟪cursor⟫\")\n  }\n}",
    },
    CompletionSnippet {
        label: "se · condição",
        text: "se (⟪cursor⟫) {\n  \n} senao {\n  \n}",
    },
    CompletionSnippet {
        label: "enquanto · laço",
        text: "enquanto (⟪cursor⟫) {\n  \n}",
    },
    CompletionSnippet {
        label: "escreva",
        text: "escreva(\"⟪cursor⟫\")",
    },
];

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_portugol_interpreter::editor_declared_identifiers(source)
}

pub(crate) fn library_import_context(
    chars: &[char],
    cursor: usize,
) -> Option<LibraryImportContext> {
    let source: String = chars.iter().collect();
    let context = potoo_portugol_interpreter::editor_library_context(&source, cursor)?;
    Some(LibraryImportContext {
        detail: "Biblioteca Portugol 2.0",
        start: context.start,
        prefix: context.prefix,
        needs_quote: false,
    })
}

pub(crate) fn library_members(source: &str, cursor: usize, owner: &str) -> &'static [&'static str] {
    potoo_portugol_interpreter::editor_library_members(source, cursor, owner)
}

pub(crate) fn libraries() -> &'static [&'static str] {
    potoo_portugol_interpreter::catalog::LIBRARIES
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn library_completion_includes_registered_members_and_constants() {
        for library in libraries() {
            let members = potoo_portugol_interpreter::catalog::library_members(library);
            assert!(!members.is_empty(), "{library}");
            assert_eq!(
                members.iter().collect::<HashSet<_>>().len(),
                members.len(),
                "{library}"
            );
        }
        let source = "programa {\n inclua biblioteca Graficos --> g\n funcao inicio() { g. }\n}";
        let cursor = source
            .chars()
            .position(|character| character == '}')
            .unwrap();
        let members = library_members(source, cursor, "g");
        for member in [
            "COR_VERDE",
            "CANAL_R",
            "desenhar_poligono",
            "carregar_fonte",
            "obter_RGB",
        ] {
            assert!(members.contains(&member), "{member}");
        }
        assert!(
            potoo_portugol_interpreter::catalog::library_members("Teclado")
                .contains(&"TECLA_ENTER")
        );
        assert!(
            potoo_portugol_interpreter::catalog::library_members("Objetos")
                .contains(&"obter_tamanho_vetor_propriedade")
        );
        assert!(
            potoo_portugol_interpreter::catalog::library_members("Arquivos")
                .contains(&"MODO_ACRESCENTAR")
        );
        assert!(
            potoo_portugol_interpreter::catalog::library_members("Calendario")
                .contains(&"MES_JANEIRO")
        );
        assert!(
            potoo_portugol_interpreter::catalog::library_members("Sons")
                .contains(&"obter_volume_reproducao")
        );
    }
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    library_import_context: Some(library_import_context),
    libraries: Some(libraries),
    library_members: Some(library_members),
    ..CompletionAdapter::new(catalog, declared_identifiers)
};
