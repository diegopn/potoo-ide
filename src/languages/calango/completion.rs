use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, identifier_at_start,
};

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

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "algoritmo",
    "principal",
    "fimPrincipal",
    "inteiro",
    "real",
    "logico",
    "caracter",
    "texto",
    "funcao",
    "fimFuncao",
    "procedimento",
    "fimProcedimento",
    "ref",
    "retorna",
    "se",
    "entao",
    "senao",
    "senaoSe",
    "fimSe",
    "escolha",
    "caso",
    "outroCaso",
    "fimEscolha",
    "para",
    "de",
    "ate",
    "passo",
    "faca",
    "fimPara",
    "enquanto",
    "fimEnquanto",
    "interrompa",
    "escreva",
    "escreval",
    "leia",
    "leiaCaracter",
    "verdadeiro",
    "falso",
    "e",
    "ou",
    "nao",
    "mod",
];

pub(crate) fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: LANGUAGE_KEYWORDS,
        functions: &[
            "limpaTela",
            "abs",
            "absoluto",
            "aleatorio",
            "asciiCaracter",
            "caracterAscii",
            "caracterTexto",
            "comparaTexto",
            "convCaractTexto",
            "convTextoCaract",
            "copia",
            "exp",
            "maiusculo",
            "maiusculoCaracter",
            "minusculo",
            "minusculoCaracter",
            "pi",
            "raizQuadrada",
            "tamanhoTexto",
        ],
        snippets: SNIPPETS,
    }
}

pub(crate) fn declared_identifiers(source: &str, _: usize) -> Vec<String> {
    let types = &["inteiro", "real", "logico", "caracter", "texto"][..];
    let mut names = Vec::new();
    let code = super::syntax_analysis::views::without_literals_and_comments(source);
    let mut add = |text: &str| {
        let name = identifier_at_start(text.trim_start());
        if !name.is_empty() && !names.iter().any(|existing| existing == name) {
            names.push(name.to_owned());
        }
    };
    for line in code.lines() {
        let mut parts = line.split_whitespace();
        let first = parts.next().unwrap_or_default();
        if types.contains(&first) {
            let declaration = line.trim_start().strip_prefix(first).unwrap_or_default();
            for item in declaration.split(';').next().unwrap_or_default().split(',') {
                add(item);
            }
        } else if first == "funcao" || first == "procedimento" {
            let Some((header, parameters)) = line.split_once('(') else {
                continue;
            };
            if let Some(name) = header.split_whitespace().last() {
                add(name);
            }
            if let Some((parameters, _)) = parameters.split_once(')') {
                for parameter in parameters.split(',') {
                    let mut words = parameter.split_whitespace().peekable();
                    if words.peek() == Some(&"ref") {
                        words.next();
                    }
                    if words.next().is_some_and(|word| types.contains(&word)) {
                        if words.peek() == Some(&"ref") {
                            words.next();
                        }
                        if let Some(name) = words.next() {
                            add(name);
                        }
                    }
                }
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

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

pub(crate) static ADAPTER: CompletionAdapter =
    CompletionAdapter::new(catalog, declared_identifiers);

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
