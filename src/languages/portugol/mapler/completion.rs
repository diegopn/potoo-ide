use crate::features::source::{SourceTokenKind, token_text, tokenize};
use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};
use crate::languages::portugol::mapler::syntax_analysis::lexer;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "variaveis",
    "inicio",
    "fim",
    "inteiro",
    "real",
    "logico",
    "cadeia",
    "caractere",
    "vetor",
    "de",
    "modulo",
    "escrever",
    "ler",
    "se",
    "entao",
    "senao",
    "enquanto",
    "para",
    "ate",
    "passo",
    "faca",
    "repita",
    "verdadeiro",
    "falso",
    "e",
    "ou",
    "nao",
];

pub(crate) fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: LANGUAGE_KEYWORDS,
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
    let tokens = tokenize(source, &lexer::CONFIG)
        .into_iter()
        .filter(|token| token.kind != SourceTokenKind::Newline)
        .collect::<Vec<_>>();
    let text = |index: usize| {
        tokens
            .get(index)
            .and_then(|token| token_text(source, token))
    };
    let Some(mut index) = (0..tokens.len()).find(|&index| text(index) == Some("variaveis")) else {
        return Vec::new();
    };
    index += 1;
    let mut names = Vec::new();
    while index < tokens.len() && text(index) != Some("inicio") {
        let mut group = Vec::new();
        while tokens
            .get(index)
            .is_some_and(|token| token.kind == SourceTokenKind::Word)
            && text(index) != Some("inicio")
        {
            group.push(text(index).unwrap_or_default());
            index += 1;
            if text(index) != Some(",") {
                break;
            }
            index += 1;
        }
        if text(index) == Some(":") {
            for name in group {
                if !names.iter().any(|existing| existing == name) {
                    names.push(name.to_owned());
                }
            }
        }
        while index < tokens.len() && !matches!(text(index), Some(";") | Some("inicio")) {
            index += 1;
        }
        if text(index) == Some(";") {
            index += 1;
        }
    }
    names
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
            ["x", "y", "z"]
        );
        assert!(declared_identifiers("inicio\nescrever \"variaveis\";\nfim.", 0).is_empty());
    }
}
