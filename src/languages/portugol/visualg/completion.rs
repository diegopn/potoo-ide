use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_visualg_interpreter::LANGUAGE_KEYWORDS;

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_visualg_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_visualg_interpreter::BUILTIN_FUNCTIONS,
        snippets: VISUALG_SNIPPETS,
    }
}

const VISUALG_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "algoritmo · estrutura inicial",
        text: "algoritmo \"exemplo\"\nvar\n  ⟪cursor⟫: inteiro\ninicio\n  escreval(\"Olá!\")\nfimalgoritmo",
    },
    CompletionSnippet {
        label: "se · condição",
        text: "se ⟪cursor⟫ entao\n  \nsenao\n  \nfimse",
    },
    CompletionSnippet {
        label: "enquanto · laço",
        text: "enquanto ⟪cursor⟫ faca\n  \nfimenquanto",
    },
    CompletionSnippet {
        label: "escreval",
        text: "escreval(\"⟪cursor⟫\")",
    },
];

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_visualg_interpreter::editor_declared_identifiers(source)
}

pub(crate) static ADAPTER: CompletionAdapter =
    CompletionAdapter::new(catalog, declared_identifiers);

#[cfg(test)]
mod tests {
    use super::declared_identifiers;

    #[test]
    fn completion_uses_parsed_groups_and_routine_parameters() {
        let source = r#"algoritmo "teste"
var
  a, b: inteiro
procedimento mostrar(x: inteiro)
var
  y: inteiro
inicio
  escreval(x)
fimprocedimento
inicio
  mostrar(a)
fimalgoritmo
"#;
        assert_eq!(
            declared_identifiers(source, 0),
            ["a", "b", "mostrar", "x", "y"]
        );
    }

    #[test]
    fn incomplete_declarations_do_not_add_guessed_names() {
        let source = "algoritmo \"teste\"\nvar\na, b: inteiro\nc: ";
        assert_eq!(declared_identifiers(source, 0), ["a", "b"]);
    }
}
