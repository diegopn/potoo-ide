use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionSnippet, CompletionSyntax,
    CursorLexicalContext, cursor_lexical_context_for, identifier_at_start,
};
use crate::languages::model::Language;

const GLOSSA_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "ΑΝ",
        text: "ΑΝ ⟪cursor⟫ ΤΟΤΕ\n  \nΤΕΛΟΣ_ΑΝ",
    },
    CompletionSnippet {
        label: "ΓΙΑ",
        text: "ΓΙΑ ⟪cursor⟫ ΑΠΟ 1 ΜΕΧΡΙ 10 ΕΠΑΝΑΛΑΒΕ\n  \nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ",
    },
    CompletionSnippet {
        label: "ΓΡΑΨΕ",
        text: "ΓΡΑΨΕ ⟪cursor⟫",
    },
];
const CAMBRIDGE_SNIPPETS: &[CompletionSnippet] = &[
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
];
const ALGOBOX_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "SI",
        text: "SI (⟪cursor⟫) ALORS\nDEBUT_SI\n  \nFIN_SI",
    },
    CompletionSnippet {
        label: "POUR",
        text: "POUR ⟪cursor⟫ ALLANT_DE 1 A 10\nDEBUT_POUR\n  \nFIN_POUR",
    },
    CompletionSnippet {
        label: "AFFICHER",
        text: "AFFICHER ⟪cursor⟫",
    },
];
const LSE_SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "SI",
        text: "10 SI ⟪cursor⟫ ALORS ALLER EN 30\n20 ALLER EN 40\n30 AFFICHER 'Oui'\n40 TERMINER",
    },
    CompletionSnippet {
        label: "AFFICHER",
        text: "10 AFFICHER ⟪cursor⟫\n20 TERMINER",
    },
];

fn catalog(
    keywords: &'static [&'static str],
    snippets: &'static [CompletionSnippet],
) -> CompletionCatalog {
    CompletionCatalog {
        keywords,
        functions: &[],
        snippets,
    }
}

fn glossa_catalog() -> CompletionCatalog {
    catalog(super::glossa::LANGUAGE_KEYWORDS, GLOSSA_SNIPPETS)
}
fn cambridge_catalog() -> CompletionCatalog {
    catalog(super::cambridge::LANGUAGE_KEYWORDS, CAMBRIDGE_SNIPPETS)
}
fn algobox_catalog() -> CompletionCatalog {
    catalog(super::algobox::LANGUAGE_KEYWORDS, ALGOBOX_SNIPPETS)
}
fn lse_catalog() -> CompletionCatalog {
    catalog(super::lse::LANGUAGE_KEYWORDS, LSE_SNIPPETS)
}

fn slash_context(source: &str, cursor: usize) -> CursorLexicalContext {
    cursor_lexical_context_for(source, cursor, CompletionSyntax::default())
}

// Glossa and LSE use different comment markers and allow doubled quote escapes.
fn numbered_context(source: &str, cursor: usize, lse: bool) -> CursorLexicalContext {
    let chars: Vec<char> = source.chars().take(cursor).collect();
    let mut quote = false;
    let mut comment = false;
    let mut line_start = 0;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\n' => {
                quote = false;
                comment = false;
                line_start = i + 1;
            }
            _ if comment => {}
            '\'' if quote && chars.get(i + 1) == Some(&'\'') => {
                i += 1;
            }
            '\'' => quote = !quote,
            '!' if !quote && !lse => comment = true,
            '*' if !quote
                && lse
                && chars[line_start..i]
                    .iter()
                    .all(|c| c.is_ascii_digit() || c.is_whitespace() || *c == '?') =>
            {
                comment = true
            }
            _ => {}
        }
        i += 1;
    }
    CursorLexicalContext {
        in_comment: comment,
        in_string: quote,
    }
}

fn glossa_context(s: &str, c: usize) -> CursorLexicalContext {
    numbered_context(s, c, false)
}
fn lse_context(s: &str, c: usize) -> CursorLexicalContext {
    numbered_context(s, c, true)
}

fn identifiers(source: &str, language: Language) -> Vec<String> {
    let masked = match language {
        Language::Glossa => super::glossa::views::without_literals_and_comments(source),
        Language::Lse => super::lse::views::without_literals_and_comments(source),
        _ => super::support::without_literals_and_comments(source),
    };
    let mut names = Vec::<String>::new();
    let mut add = |candidate: &str| {
        let name = identifier_at_start(candidate.trim());
        if !name.is_empty() && !names.iter().any(|known| known.eq_ignore_ascii_case(name)) {
            names.push(name.to_owned());
        }
    };
    for line in masked.lines().map(str::trim) {
        let line = if language == Language::Lse {
            line.trim_start_matches('?')
                .trim_start()
                .split_once(char::is_whitespace)
                .map_or("", |(_, body)| body.trim())
        } else {
            line
        };
        let upper = line.to_uppercase();
        match language {
            Language::Cambridge if upper.starts_with("DECLARE ") => {
                if let Some((name, _)) = line[8..].split_once(':') {
                    add(name);
                }
            }
            Language::AlgoBox if upper.contains(" EST_DU_TYPE ") => add(line),
            Language::Glossa if line.contains(':') => {
                if let Some((_, declarations)) = line.split_once(':') {
                    for name in declarations.split(',') {
                        add(name);
                    }
                }
            }
            _ => {}
        }
        if let Some((target, _)) = line.split_once('←').or_else(|| line.split_once("<-")) {
            add(target);
        } else if language == Language::AlgoBox {
            if let Some(position) = line.to_ascii_uppercase().find(" PREND_LA_VALEUR ") {
                add(&line[..position]);
            }
        }
    }
    names
}

fn glossa_identifiers(s: &str) -> Vec<String> {
    identifiers(s, Language::Glossa)
}
fn cambridge_identifiers(s: &str) -> Vec<String> {
    identifiers(s, Language::Cambridge)
}
fn algobox_identifiers(s: &str) -> Vec<String> {
    identifiers(s, Language::AlgoBox)
}
fn lse_identifiers(s: &str) -> Vec<String> {
    identifiers(s, Language::Lse)
}

pub(crate) static GLOSSA: CompletionAdapter = CompletionAdapter {
    catalog: glossa_catalog,
    cursor_lexical_context: glossa_context,
    library_import_context: None,
    libraries: None,
    library_members: None,
    declared_identifiers: glossa_identifiers,
};
pub(crate) static CAMBRIDGE: CompletionAdapter = CompletionAdapter {
    catalog: cambridge_catalog,
    cursor_lexical_context: slash_context,
    library_import_context: None,
    libraries: None,
    library_members: None,
    declared_identifiers: cambridge_identifiers,
};
pub(crate) static ALGOBOX: CompletionAdapter = CompletionAdapter {
    catalog: algobox_catalog,
    cursor_lexical_context: slash_context,
    library_import_context: None,
    libraries: None,
    library_members: None,
    declared_identifiers: algobox_identifiers,
};
pub(crate) static LSE: CompletionAdapter = CompletionAdapter {
    catalog: lse_catalog,
    cursor_lexical_context: lse_context,
    library_import_context: None,
    libraries: None,
    library_members: None,
    declared_identifiers: lse_identifiers,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_declarations_and_assignments() {
        assert_eq!(
            cambridge_identifiers("DECLARE count : INTEGER\ncount <- 1"),
            ["count"]
        );
        assert_eq!(
            algobox_identifiers("nombre EST_DU_TYPE NOMBRE\nnombre PREND_LA_VALEUR 2"),
            ["nombre"]
        );
        assert_eq!(lse_identifiers("10 S <- 0\n20 N <- 1"), ["S", "N"]);
        assert_eq!(glossa_identifiers("ΑΚΕΡΑΙΕΣ: α, β\nα <- 1"), ["α", "β"]);
    }

    #[test]
    fn handles_comments_and_doubled_quotes() {
        assert!(glossa_context("ΓΡΑΨΕ 'α!β' ! note", 100).in_comment);
        assert!(lse_context("10 * note", 100).in_comment);
        assert!(!lse_context("10 AFFICHER 'a*b'", 100).in_comment);
    }
}
