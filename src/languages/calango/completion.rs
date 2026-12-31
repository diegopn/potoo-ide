use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "se · bloco",
        text: "se (⟪cursor⟫) entao\n    \nsenao\n    \nfimSe",
    },
    CompletionSnippet {
        label: "para · bloco",
        text: "para ⟪cursor⟫i de 0 ate 9 passo 1 faca\n    \nfimPara",
    },
    CompletionSnippet {
        label: "enquanto · bloco",
        text: "enquanto (⟪cursor⟫) faca\n    \nfimEnquanto",
    },
    CompletionSnippet {
        label: "escreval",
        text: "escreval(⟪cursor⟫);",
    },
    CompletionSnippet {
        label: "leia",
        text: "leia(⟪cursor⟫);",
    },
];

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_calango_interpreter::LANGUAGE_KEYWORDS;

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_calango_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_calango_interpreter::BUILTINS,
        snippets: SNIPPETS,
    }
}

pub(crate) fn declared_identifiers(source: &str, cursor: usize) -> Vec<String> {
    cancellable_identifiers(source, cursor, &|| false).unwrap_or_default()
}

fn cancellable_identifiers(
    source: &str,
    _: usize,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<String>> {
    let recovered = super::analysis_cache::recover(source, cancelled)?;
    let names = recovered
        .program
        .as_ref()
        .map(potoo_calango_interpreter::editor_identifiers)
        .unwrap_or_default();
    (!cancelled()).then_some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_completion_stops_recovery() {
        use std::cell::Cell;
        let source = format!("{}\n", super::super::examples::SAMPLE).repeat(20);
        let checks = Cell::new(0);
        let result = cancellable_identifiers(&source, 0, &|| {
            checks.set(checks.get() + 1);
            checks.get() >= 3
        });
        assert!(result.is_none());
        assert_eq!(checks.get(), 3);
    }

    #[test]
    fn completion_includes_reference_keywords_and_builtin_alias() {
        for word in ["ref", "fimFuncao", "fimProcedimento", "mod", "leiaCaracter"] {
            assert!(catalog().keywords.contains(&word));
        }
        assert!(catalog().functions.contains(&"absoluto"));
    }

    #[test]
    fn completion_finds_grouped_declarations_and_routine_parameters() {
        let source = r#"algoritmo teste;
funcao inteiro dobro(ref inteiro valor, real ref taxa)
    inteiro a, b[3], c;
    // inteiro falsoNome;
    escreval("inteiro outroNome;");
    retorna valor;
fimFuncao
procedimento limpar(texto nome)
fimProcedimento
principal
    logico ativo;
fimPrincipal"#;
        let names = declared_identifiers(source, 0);
        for name in [
            "dobro", "valor", "taxa", "a", "b", "c", "limpar", "nome", "ativo",
        ] {
            assert!(names.iter().any(|item| item == name), "{name}");
        }
        assert!(
            !names
                .iter()
                .any(|name| name == "falsoNome" || name == "outroNome")
        );
    }
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    cancellable_identifiers: Some(cancellable_identifiers),
    ..CompletionAdapter::new(catalog, declared_identifiers)
};

#[cfg(test)]
mod snippet_tests {
    use super::SNIPPETS;

    #[test]
    fn snippets_parse_in_a_program() {
        for snippet in SNIPPETS {
            let body = snippet.text.replace("⟪cursor⟫", "");
            let body = match snippet.label {
                "se · bloco" | "enquanto · bloco" => body.replace("()", "(verdadeiro)"),
                "escreval" | "leia" => body.replace("()", "(valor)"),
                _ => body,
            };
            let source = format!(
                "algoritmo teste;\nprincipal\n inteiro i;\n inteiro valor;\n{body}\nfimPrincipal"
            );
            potoo_calango_interpreter::parse(&source)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", snippet.label));
        }
    }
}
