use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, add_routine, collect_identifiers,
    identifier_at_start,
};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "Si · condición",
        text: "Si ⟪cursor⟫ Entonces\n    \nSino\n    \nFinSi",
    },
    CompletionSnippet {
        label: "Mientras · ciclo",
        text: "Mientras ⟪cursor⟫ Hacer\n    \nFinMientras",
    },
    CompletionSnippet {
        label: "Para · ciclo",
        text: "Para ⟪cursor⟫ <- 1 Hasta 10 Hacer\n    \nFinPara",
    },
    CompletionSnippet {
        label: "Definir · variable",
        text: "Definir ⟪cursor⟫ Como Entero",
    },
    CompletionSnippet {
        label: "Escribir",
        text: "Escribir ⟪cursor⟫",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: &[
            "Algoritmo",
            "FinAlgoritmo",
            "Proceso",
            "FinProceso",
            "Definir",
            "Como",
            "Entero",
            "Enteros",
            "Real",
            "Reales",
            "Logico",
            "Caracter",
            "Cadena",
            "Texto",
            "Escribir",
            "Imprimir",
            "Mostrar",
            "Informar",
            "Leer",
            "Si",
            "Entonces",
            "Sino",
            "FinSi",
            "Mientras",
            "Hacer",
            "FinMientras",
            "Para",
            "Desde",
            "Hasta",
            "Con",
            "Paso",
            "FinPara",
            "Repetir",
            "Que",
            "Segun",
            "FinSegun",
            "Caso",
            "Dimension",
            "Funcion",
            "FinFuncion",
            "SubProceso",
            "FinSubProceso",
            "SubAlgoritmo",
            "FinSubAlgoritmo",
            "Por",
            "Valor",
            "Referencia",
            "Verdadero",
            "Falso",
        ],
        functions: &[
            "RC",
            "RAIZ",
            "ABS",
            "LN",
            "EXP",
            "SEN",
            "ASEN",
            "COS",
            "ACOS",
            "TAN",
            "ATAN",
            "TRUNC",
            "REDON",
            "LONGITUD",
            "SUBCADENA",
            "MAYUSCULAS",
            "MINUSCULAS",
            "CONVERTIRANUMERO",
        ],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    collect_identifiers(
        &crate::languages::support::without_literals_and_comments(source),
        |line, add| {
            let word = identifier_at_start(line);
            let rest = &line[word.len()..];
            if word.eq_ignore_ascii_case("Definir") {
                if let Some(como) = rest.char_indices().find_map(|(index, _)| {
                    let suffix = &rest[index..];
                    let token = suffix.split_whitespace().next()?;
                    (suffix.starts_with(token)
                        && token.eq_ignore_ascii_case("como")
                        && (index == 0 || rest[..index].ends_with(char::is_whitespace)))
                    .then_some(index)
                }) {
                    for name in rest[..como].split(',') {
                        add(name);
                    }
                }
            } else if word.eq_ignore_ascii_case("Dimension") {
                for name in rest.split(',') {
                    add(name);
                }
            } else if ["Funcion", "Función", "SubProceso", "SubAlgoritmo"]
                .iter()
                .any(|keyword| word.eq_ignore_ascii_case(keyword))
            {
                let header = rest.trim();
                let routine = if let Some((result, routine)) =
                    header.split_once("<-").or_else(|| header.split_once('='))
                {
                    add(result);
                    routine
                } else {
                    header
                };
                add_routine(routine, add);
            }
        },
    )
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);
