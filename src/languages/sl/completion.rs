use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, add_routine, collect_identifiers,
    identifier_at_start,
};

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
        keywords: &[
            "programa",
            "variables",
            "var",
            "inicio",
            "fin",
            "numerico",
            "cadena",
            "logico",
            "booleano",
            "vector",
            "matriz",
            "registro",
            "tipos",
            "constantes",
            "subrutina",
            "retorna",
            "imprimir",
            "leer",
            "si",
            "sino",
            "mientras",
            "repetir",
            "hasta",
            "desde",
            "paso",
            "eval",
            "caso",
            "verdadero",
            "falso",
            "y",
            "o",
            "no",
        ],
        functions: &[],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    collect_identifiers(
        &crate::languages::support::without_literals_and_comments(source),
        |line, add| {
            let word = identifier_at_start(line);
            let rest = &line[word.len()..];
            if word.eq_ignore_ascii_case("subrutina") {
                add_routine(rest, add);
            } else if let Some((names, _)) = line.split_once(':') {
                for name in names.split(',') {
                    add(name);
                }
            } else if rest.trim_start().starts_with('=') && !rest.trim_start().starts_with("==") {
                add(word);
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);
