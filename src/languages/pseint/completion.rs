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
        keywords: super::LANGUAGE_KEYWORDS,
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
            "CONVERTIRANÚMERO",
            "CONVERTIRATEXTO",
            "CONCATENAR",
            "MAYÚSCULAS",
            "MINÚSCULAS",
            "AZAR",
            "ALEATORIO",
            "PI",
            "EULER",
        ],
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    collect_identifiers(
        &super::without_literals_and_comments(source),
        |line, add| {
            let word = identifier_at_start(line);
            let rest = &line[word.len()..];
            let keyword = word.to_uppercase();
            if keyword == "DEFINIR" {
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
            } else if matches!(keyword.as_str(), "DIMENSION" | "DIMENSIÓN") {
                for name in rest.split(',') {
                    add(name);
                }
            } else if matches!(
                keyword.as_str(),
                "FUNCION" | "FUNCIÓN" | "SUBPROCESO" | "SUBALGORITMO"
            ) {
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

#[cfg(test)]
mod tests {
    use super::identifiers;

    #[test]
    fn recognizes_accented_and_mixed_case_declarations() {
        let source = "DiMeNsIóN datos[3]\nFUNCIÓN resultado <- sumar(valor)\n// Definir oculto Como Entero\nEscribir 'Definir falso Como Entero'";
        let names = identifiers(source, 0);
        for name in ["datos", "resultado", "sumar", "valor"] {
            assert!(names.iter().any(|item| item == name), "{names:?}");
        }
        assert!(!names.iter().any(|item| item == "oculto"));
    }
}
