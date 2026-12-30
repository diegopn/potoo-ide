use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_mapler_interpreter::LANGUAGE_KEYWORDS;

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_mapler_interpreter::LANGUAGE_KEYWORDS,
        functions: &[],
        snippets: SNIPPETS,
    }
}

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "se · bloco",
        text: "se ⟪cursor⟫verdadeiro entao\n    \nsenao\n    \nfim se;",
    },
    CompletionSnippet {
        label: "para · bloco",
        text: "para ⟪cursor⟫i de 1 ate 10 passo 1 faca\n    \nfim para;",
    },
    CompletionSnippet {
        label: "enquanto · bloco",
        text: "enquanto ⟪cursor⟫verdadeiro faca\n    \nfim enquanto;",
    },
    CompletionSnippet {
        label: "escrever",
        text: "escrever ⟪cursor⟫\"texto\";",
    },
    CompletionSnippet {
        label: "ler",
        text: "ler ⟪cursor⟫variavel;",
    },
];

#[cfg(test)]
mod snippet_tests {
    use super::SNIPPETS;

    #[test]
    fn snippets_parse_in_current_syntax() {
        for snippet in SNIPPETS {
            let body = snippet.text.replace("⟪cursor⟫", "");
            let source =
                format!("variaveis\n i: inteiro;\n variavel: inteiro;\ninicio\n{body}\nfim.");
            potoo_mapler_interpreter::parse(&source)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", snippet.label));
        }
    }
}

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_mapler_interpreter::declared_identifiers(source)
}

pub(crate) static ADAPTER: CompletionAdapter =
    CompletionAdapter::new(catalog, declared_identifiers);

#[cfg(test)]
mod tests {
    use super::declared_identifiers;

    #[test]
    fn mapler_completion_collects_declaration_groups_only() {
        let source = r#"// variaveis falsa: inteiro;
variaveis
  a, b: inteiro; valores: vetor [1..3] de real;
  mostrar: modulo;
inicio
  ler a;
  escrever b;
  mostrar;
fim.
modulo mostrar;
  escrever "nome: cadeia;";
fim modulo;
"#;
        assert_eq!(
            declared_identifiers(source, 0),
            ["a", "b", "valores", "mostrar"]
        );
    }

    #[test]
    fn mapler_completion_keeps_finished_declarations_while_editing() {
        assert_eq!(
            declared_identifiers("variaveis\nx, y: inteiro;\nz: ", 0),
            ["x", "y"]
        );
        assert!(declared_identifiers("inicio\nescrever \"variaveis\";\nfim.", 0).is_empty());
    }
}
