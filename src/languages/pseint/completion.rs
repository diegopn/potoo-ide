use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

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
        keywords: potoo_pseint_interpreter::LANGUAGE_KEYWORDS,
        functions: potoo_pseint_interpreter::BUILTIN_FUNCTIONS,
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_pseint_interpreter::declared_names(source)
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
