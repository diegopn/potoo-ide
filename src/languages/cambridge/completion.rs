use crate::languages::completion::{CompletionAdapter, CompletionCatalog, CompletionSnippet};

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "IF",
        text: "IF ⟪cursor⟫ THEN\n  \nELSE\n  \nENDIF",
    },
    CompletionSnippet {
        label: "FOR",
        text: "FOR ⟪cursor⟫ <- 1 TO 10\n  \nNEXT",
    },
    CompletionSnippet {
        label: "DECLARE",
        text: "DECLARE ⟪cursor⟫ : INTEGER",
    },
    CompletionSnippet {
        label: "WHILE",
        text: "WHILE ⟪cursor⟫ DO\n  \nENDWHILE",
    },
    CompletionSnippet {
        label: "REPEAT",
        text: "REPEAT\n  \nUNTIL ⟪cursor⟫",
    },
    CompletionSnippet {
        label: "ARRAY",
        text: "DECLARE ⟪cursor⟫ : ARRAY[1:10] OF INTEGER",
    },
    CompletionSnippet {
        label: "PROCEDURE",
        text: "PROCEDURE ⟪cursor⟫Nome(BYVAL valor : INTEGER)\n  OUTPUT valor\nENDPROCEDURE",
    },
    CompletionSnippet {
        label: "FUNCTION",
        text: "FUNCTION ⟪cursor⟫Nome(valor : INTEGER) RETURNS INTEGER\n  RETURN valor\nENDFUNCTION",
    },
    CompletionSnippet {
        label: "OPENFILE",
        text: "OPENFILE ⟪cursor⟫\"dados.txt\" FOR READ\nCLOSEFILE \"dados.txt\"",
    },
];

fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: potoo_cambridge_pseudocode_interpreter::COMPLETION_KEYWORDS,
        functions: potoo_cambridge_pseudocode_interpreter::BUILTIN_FUNCTIONS,
        snippets: SNIPPETS,
    }
}

fn identifiers(source: &str, _: usize) -> Vec<String> {
    potoo_cambridge_pseudocode_interpreter::editor_identifiers(source)
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter::new(catalog, identifiers);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_parse_in_current_edition() {
        for snippet in SNIPPETS {
            let text = snippet.text.replace("⟪cursor⟫", "indice");
            let text = if snippet.label == "PROCEDURE" || snippet.label == "FUNCTION" {
                text.replace("indiceNome", "Nome")
            } else if snippet.label == "OPENFILE" {
                text.replace("indice", "")
            } else {
                text
            };
            let source = format!("DECLARE controle : INTEGER\n{text}\n");
            potoo_cambridge_pseudocode_interpreter::parse(&source, super::super::EDITION)
                .unwrap_or_else(|errors| panic!("{}: {errors:?}", snippet.label));
        }
    }
}
