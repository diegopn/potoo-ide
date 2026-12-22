use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, CompletionSyntax,
    CursorLexicalContext, cursor_lexical_context_for, identifier_at_start,
};
use crate::languages::model::Language;

const PSEINT_SNIPPETS: &[CompletionSnippet] = &[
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

const SL_SNIPPETS: &[CompletionSnippet] = &[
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

const AP_CSP_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "IF · condition",
        text: "IF (⟪cursor⟫) {\n    \n} ELSE {\n    \n}",
    },
    CompletionSnippet {
        label: "REPEAT · loop",
        text: "REPEAT ⟪cursor⟫ TIMES {\n    \n}",
    },
    CompletionSnippet {
        label: "FOR EACH · loop",
        text: "FOR EACH ⟪cursor⟫ IN items {\n    \n}",
    },
    CompletionSnippet {
        label: "DISPLAY",
        text: "DISPLAY(⟪cursor⟫)",
    },
    CompletionSnippet {
        label: "PROCEDURE",
        text: "PROCEDURE ⟪cursor⟫() {\n    \n}",
    },
];

fn pseint_catalog() -> CompletionCatalog {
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
        snippets: PSEINT_SNIPPETS,
    }
}

fn sl_catalog() -> CompletionCatalog {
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
        snippets: SL_SNIPPETS,
    }
}

fn ap_csp_catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: &[
            "DISPLAY",
            "INPUT",
            "RANDOM",
            "LENGTH",
            "APPEND",
            "INSERT",
            "REMOVE",
            "CAN_MOVE",
            "MOVE_FORWARD",
            "ROTATE_LEFT",
            "ROTATE_RIGHT",
            "IF",
            "ELSE",
            "REPEAT",
            "UNTIL",
            "TIMES",
            "FOR",
            "EACH",
            "IN",
            "PROCEDURE",
            "RETURN",
            "TRUE",
            "FALSE",
            "AND",
            "OR",
            "NOT",
            "MOD",
        ],
        functions: &[],
        snippets: AP_CSP_SNIPPETS,
    }
}

fn lexical_context(source: &str, cursor: usize) -> CursorLexicalContext {
    cursor_lexical_context_for(source, cursor, CompletionSyntax::default())
}

fn identifiers(source: &str, language: Language) -> Vec<String> {
    // Mask strings and comments before inspecting declarations or assignments.
    let masked = super::support::without_literals_and_comments(source);
    let mut names = Vec::<String>::new();
    let mut add = |candidate: &str| {
        let name = identifier_at_start(candidate);
        if name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_')
            && !names.iter().any(|known| known.eq_ignore_ascii_case(name))
        {
            names.push(name.to_owned());
        }
    };
    for line in masked.lines().map(str::trim) {
        let word = identifier_at_start(line);
        let rest = &line[word.len()..];
        if language == Language::PseInt && word.eq_ignore_ascii_case("Definir") {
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
        } else if language == Language::PseInt && word.eq_ignore_ascii_case("Dimension") {
            for name in rest.split(',') {
                add(name);
            }
        } else if language == Language::PseInt
            && ["Funcion", "Función", "SubProceso", "SubAlgoritmo"]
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
            add(routine);
            if let Some((_, args)) = routine.split_once('(') {
                if let Some((args, _)) = args.split_once(')') {
                    for arg in args.split(',') {
                        add(arg);
                    }
                }
            }
        } else if language == Language::Sl {
            if word.eq_ignore_ascii_case("subrutina") {
                add(rest);
                if let Some((_, args)) = rest.split_once('(') {
                    if let Some((args, _)) = args.split_once(')') {
                        for arg in args.split(',') {
                            add(arg);
                        }
                    }
                }
            } else if let Some((names, _)) = line.split_once(':') {
                for name in names.split(',') {
                    add(name);
                }
            } else if rest.trim_start().starts_with('=') && !rest.trim_start().starts_with("==") {
                add(word);
            }
        } else if language == Language::ApCsp {
            if word.eq_ignore_ascii_case("PROCEDURE") {
                add(rest);
                if let Some((_, args)) = rest.split_once('(') {
                    if let Some((args, _)) = args.split_once(')') {
                        for arg in args.split(',') {
                            add(arg);
                        }
                    }
                }
            }
            if let Some((target, _)) = line.split_once('←') {
                add(target);
            }
        }
    }
    names
}

fn pseint_identifiers(source: &str) -> Vec<String> {
    identifiers(source, Language::PseInt)
}
fn sl_identifiers(source: &str) -> Vec<String> {
    identifiers(source, Language::Sl)
}
fn ap_csp_identifiers(source: &str) -> Vec<String> {
    identifiers(source, Language::ApCsp)
}

const fn adapter(
    catalog: fn() -> CompletionCatalog,
    declared_identifiers: fn(&str) -> Vec<String>,
) -> CompletionAdapter {
    CompletionAdapter {
        catalog,
        cursor_lexical_context: lexical_context,
        library_import_context: None,
        libraries: None,
        library_members: None,
        declared_identifiers,
    }
}

pub(crate) static PSEINT: CompletionAdapter = adapter(pseint_catalog, pseint_identifiers);
pub(crate) static SL: CompletionAdapter = adapter(sl_catalog, sl_identifiers);
pub(crate) static AP_CSP: CompletionAdapter = adapter(ap_csp_catalog, ap_csp_identifiers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_expose_completion_and_snippets() {
        for language in [Language::PseInt, Language::Sl, Language::ApCsp] {
            assert!(super::super::completion::is_available(language));
            let catalog = super::super::completion::catalog(language);
            assert!(!catalog.keywords.is_empty());
            assert!(!catalog.snippets.is_empty());
            assert!(
                catalog
                    .snippets
                    .iter()
                    .all(|snippet| snippet.text.contains("⟪cursor⟫"))
            );
        }
    }

    #[test]
    fn extracts_names_without_comments_or_strings() {
        assert_eq!(
            pseint_identifiers(
                "Definir nota, suma Como Real\nDimension notas[5]\n// Definir falso Como Entero"
            ),
            ["nota", "suma", "notas"]
        );
        assert_eq!(
            sl_identifiers(
                "var\nnota: numerico\nsubrutina sumar(a: numerico, b: numerico)\ninicio\nnota = 2\nimprimir(\"falso: texto\")"
            ),
            ["nota", "sumar", "a", "b"]
        );
        assert_eq!(sl_identifiers("x, y: numerico"), ["x", "y"]);
        assert_eq!(
            pseint_identifiers("Funcion resultado <- sumar(a, b)"),
            ["resultado", "sumar", "a", "b"]
        );
        assert_eq!(
            ap_csp_identifiers(
                "score ← 1\nPROCEDURE add(a, b) {\nDISPLAY(\"fake ← 2\")\n}\n// other ← 3"
            ),
            ["score", "add", "a", "b"]
        );
    }

    #[test]
    fn suppresses_completion_in_comments_and_strings() {
        assert!(lexical_context("DISPLAY(\"// text", 100).in_string);
        assert!(lexical_context("si x { // comment", 100).in_comment);
        assert!(!lexical_context("si x {\n", 100).in_comment);
    }

    #[test]
    fn snippets_are_accepted_by_the_language_parsers() {
        for (snippet, replacement) in
            PSEINT_SNIPPETS
                .iter()
                .zip(["Verdadero", "Verdadero", "i", "x", "1"])
        {
            let body = snippet.text.replace("⟪cursor⟫", replacement);
            let source = format!("Algoritmo Prueba\n{body}\nFinAlgoritmo");
            assert!(potoo_pseint_interpreter::check(&source).is_ok(), "{source}");
        }
        for (snippet, replacement) in SL_SNIPPETS.iter().zip(["TRUE", "TRUE", "1", "x"]) {
            let body = snippet.text.replace("⟪cursor⟫", replacement);
            let source = format!("programa prueba\nvar\nx: numerico\ninicio\n{body}\nfin");
            assert!(potoo_sl_interpreter::parse(&source).is_ok(), "{source}");
        }
        for (snippet, replacement) in AP_CSP_SNIPPETS
            .iter()
            .zip(["true", "2", "item", "1", "add"])
        {
            let source = snippet.text.replace("⟪cursor⟫", replacement);
            assert!(
                potoo_ap_csp_pseudocode_interpreter::parse(&source).is_ok(),
                "{source}"
            );
        }
    }
}
