use crate::languages::completion::{
    CompletionAdapter, CompletionCatalog, CompletionItem, CompletionKind, CompletionSnippet,
};

const FUNCTIONS: &[&str] = &["ΗΜ", "ΣΥΝ", "ΕΦ", "Τ_Ρ", "ΛΟΓ", "Ε", "Α_Μ", "Α_Τ"];

const SNIPPETS: &[CompletionSnippet] = &[
    CompletionSnippet {
        label: "ΠΡΟΓΡΑΜΜΑ",
        text: "ΠΡΟΓΡΑΜΜΑ ⟪cursor⟫Όνομα\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nx <- 0\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
    },
    CompletionSnippet {
        label: "ΣΤΑΘΕΡΕΣ",
        text: "ΣΤΑΘΕΡΕΣ\n⟪cursor⟫Ν = 10",
    },
    CompletionSnippet {
        label: "ΜΕΤΑΒΛΗΤΕΣ",
        text: "ΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: ⟪cursor⟫x",
    },
    CompletionSnippet {
        label: "ΑΚΕΡΑΙΕΣ",
        text: "ΑΚΕΡΑΙΕΣ: ⟪cursor⟫x",
    },
    CompletionSnippet {
        label: "ΑΚΕΡΑΙΕΣ [vector]",
        text: "ΑΚΕΡΑΙΕΣ: ⟪cursor⟫πίνακας[10]",
    },
    CompletionSnippet {
        label: "ΠΡΑΓΜΑΤΙΚΕΣ [matrix]",
        text: "ΠΡΑΓΜΑΤΙΚΕΣ: ⟪cursor⟫πίνακας[3, 4]",
    },
    CompletionSnippet {
        label: "ΓΡΑΨΕ",
        text: "ΓΡΑΨΕ ⟪cursor⟫x",
    },
    CompletionSnippet {
        label: "ΔΙΑΒΑΣΕ",
        text: "ΔΙΑΒΑΣΕ ⟪cursor⟫x",
    },
    CompletionSnippet {
        label: "ΑΝ",
        text: "ΑΝ ⟪cursor⟫x > 0 ΤΟΤΕ\n  ΓΡΑΨΕ x\nΑΛΛΙΩΣ_ΑΝ x = 0 ΤΟΤΕ\n  ΓΡΑΨΕ 0\nΑΛΛΙΩΣ\n  ΓΡΑΨΕ x\nΤΕΛΟΣ_ΑΝ",
    },
    CompletionSnippet {
        label: "ΕΠΙΛΕΞΕ",
        text: "ΕΠΙΛΕΞΕ ⟪cursor⟫x\nΠΕΡΙΠΤΩΣΗ 1, 2\n  ΓΡΑΨΕ x\nΠΕΡΙΠΤΩΣΗ ΑΠΟ 3 ΜΕΧΡΙ 5\n  ΓΡΑΨΕ x\nΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ\n  ΓΡΑΨΕ 'Άλλο'\nΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ",
    },
    CompletionSnippet {
        label: "ΟΣΟ",
        text: "ΟΣΟ ⟪cursor⟫x < 10 ΕΠΑΝΑΛΑΒΕ\n  x <- x + 1\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ",
    },
    CompletionSnippet {
        label: "ΓΙΑ",
        text: "ΓΙΑ ⟪cursor⟫i ΑΠΟ 1 ΜΕΧΡΙ 10 ΜΕ_ΒΗΜΑ 1 ΕΠΑΝΑΛΑΒΕ\n  ΓΡΑΨΕ i\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ",
    },
    CompletionSnippet {
        label: "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ",
        text: "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ\n  ⟪cursor⟫x <- x + 1\nΜΕΧΡΙΣ_ΟΤΟΥ x >= 10",
    },
    CompletionSnippet {
        label: "ΣΥΝΑΡΤΗΣΗ",
        text: "ΣΥΝΑΡΤΗΣΗ ⟪cursor⟫όνομα(x): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nόνομα <- x\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ",
    },
    CompletionSnippet {
        label: "ΔΙΑΔΙΚΑΣΙΑ",
        text: "ΔΙΑΔΙΚΑΣΙΑ ⟪cursor⟫όνομα(x)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ",
    },
    CompletionSnippet {
        label: "ΚΑΛΕΣΕ",
        text: "ΚΑΛΕΣΕ ⟪cursor⟫όνομα(x)",
    },
];

pub(crate) fn catalog() -> CompletionCatalog {
    CompletionCatalog {
        keywords: super::LANGUAGE_KEYWORDS,
        functions: FUNCTIONS,
        snippets: SNIPPETS,
    }
}

pub(super) fn identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || matches!(c as u32, 0x0300..=0x036f)
}

pub(crate) fn identifier_at_start(source: &str) -> &str {
    let source = source.trim_start();
    let end = source
        .char_indices()
        .find_map(|(i, c)| (!identifier_char(c)).then_some(i))
        .unwrap_or(source.len());
    &source[..end]
}

pub(crate) fn word_end(chars: &[char], cursor: usize) -> usize {
    let mut end = cursor.min(chars.len());
    while end < chars.len() && identifier_char(chars[end]) {
        end += 1;
    }
    end
}

// Split declarations without treating commas in dimensions as separators.
pub(super) fn declarations(text: &str) -> Vec<&str> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut parts = Vec::new();
    for (i, c) in text.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

pub(crate) fn identifiers_at(source: &str, cursor: usize) -> Vec<String> {
    let masked = super::views::without_literals_and_comments(source);
    let statements = super::views::logical_lines(&masked);
    let line = source.chars().take(cursor).filter(|c| *c == '\n').count();
    let mut global_constants = Vec::new();
    let mut main = Vec::new();
    let mut routines = Vec::new();
    let mut locals: Vec<Vec<String>> = Vec::new();
    let mut routine = None;
    let mut section = String::new();
    let mut main_finished = false;
    for (_, raw) in &statements {
        let raw = raw.trim();
        let upper = raw.to_uppercase();
        let word = upper.split_whitespace().next().unwrap_or_default();
        match word {
            "ΣΥΝΑΡΤΗΣΗ" | "ΔΙΑΔΙΚΑΣΙΑ" => {
                if let Some(rest) = raw
                    .split_once(char::is_whitespace)
                    .map(|(_, rest)| rest.trim())
                {
                    let name = identifier_at_start(rest);
                    if !name.is_empty() {
                        routines.push(name.to_owned());
                    }
                }
                locals.push(Vec::new());
                routine = Some(locals.len() - 1);
                section.clear();
            }
            "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ" | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => {
                routine = None;
                section.clear();
            }
            "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ" => {
                main_finished = true;
                section.clear();
            }
            "ΣΤΑΘΕΡΕΣ" | "ΜΕΤΑΒΛΗΤΕΣ" | "ΑΡΧΗ" => {
                section = word.to_owned();
            }
            _ => {
                let mut names = Vec::new();
                if section == "ΣΤΑΘΕΡΕΣ" {
                    if let Some((name, _)) = raw.split_once('=') {
                        names.push(identifier_at_start(name));
                    }
                } else if section == "ΜΕΤΑΒΛΗΤΕΣ" {
                    if let Some((kind, rest)) = raw.split_once(':')
                        && matches!(
                            kind.trim().to_uppercase().as_str(),
                            "ΑΚΕΡΑΙΕΣ" | "ΠΡΑΓΜΑΤΙΚΕΣ" | "ΧΑΡΑΚΤΗΡΕΣ" | "ΛΟΓΙΚΕΣ"
                        )
                    {
                        names.extend(declarations(rest).into_iter().map(identifier_at_start));
                    }
                }
                let target = if let Some(index) = routine {
                    &mut locals[index]
                } else if !main_finished && section == "ΣΤΑΘΕΡΕΣ" {
                    &mut global_constants
                } else {
                    &mut main
                };
                target.extend(
                    names
                        .into_iter()
                        .filter(|n| !n.is_empty())
                        .map(str::to_owned),
                );
            }
        }
    }
    let mut active = None;
    let mut index = 0;
    for (n, raw) in &statements {
        let upper = raw.trim().to_uppercase();
        let word = upper.split_whitespace().next().unwrap_or_default();
        if *n > line {
            break;
        }
        match word {
            "ΣΥΝΑΡΤΗΣΗ" | "ΔΙΑΔΙΚΑΣΙΑ" => {
                active = Some(index);
                index += 1;
            }
            "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ" | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => {
                active = None
            }
            _ => {}
        }
    }
    let mut result = Vec::new();
    for name in global_constants.iter().chain(routines.iter()).chain(
        active
            .and_then(|i| locals.get(i))
            .or_else(|| {
                let end = masked
                    .lines()
                    .position(|s| s.trim().to_uppercase() == "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
                    .unwrap_or(usize::MAX);
                (line <= end).then_some(&main)
            })
            .into_iter()
            .flatten(),
    ) {
        if !result
            .iter()
            .any(|known: &String| known.to_uppercase() == name.to_uppercase())
        {
            result.push(name.clone());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continued_declarations_and_headers_respect_scope() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: α,\n& β[2, 3] ! κρυφό\nΑΡΧΗ\nΓΡΑΨΕ 'γ'\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(x,\n& y): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x,\n& y[2], τοπική\nΑΡΧΗ\nF <- x\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
        assert!(potoo_glossa_interpreter::parse(source).is_ok());
        let at = |line: usize| {
            source
                .lines()
                .take(line - 1)
                .map(|s| s.chars().count() + 1)
                .sum()
        };
        let main = identifiers_at(source, at(6));
        assert!(main.iter().any(|s| s == "β"));
        assert!(!main.iter().any(|s| s == "y" || s == "τοπική" || s == "γ"));
        let local = identifiers_at(source, at(14));
        assert!(local.iter().any(|s| s == "y"));
        assert!(local.iter().any(|s| s == "τοπική"));
        assert!(!local.iter().any(|s| s == "β"));
    }

    #[test]
    fn scopes_include_global_constants_and_routines_but_hide_other_locals() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nΜ = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: α[3, 2], κ\nΑΡΧΗ\nΓΡΑΨΕ 'fake' ! ΑΚΕΡΑΙΕΣ: κρυφό\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(β): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: β, τοπική\nΑΡΧΗ\nF <- β\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ\nΔΙΑΔΙΚΑΣΙΑ G(γ)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: γ\nΑΡΧΗ\nΓΡΑΨΕ γ\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
        let at = |line: usize| {
            source
                .lines()
                .take(line - 1)
                .map(|s| s.chars().count() + 1)
                .sum()
        };
        let main = identifiers_at(source, at(7));
        assert!(main.contains(&"α".to_owned()) && main.contains(&"Μ".to_owned()));
        assert!(!main.contains(&"β".to_owned()) && !main.contains(&"κρυφό".to_owned()));
        let function = identifiers_at(source, at(13));
        assert!(function.contains(&"β".to_owned()) && function.contains(&"F".to_owned()));
        assert!(!function.contains(&"κ".to_owned()) && !function.contains(&"γ".to_owned()));
        let procedure = identifiers_at(source, at(19));
        assert!(procedure.contains(&"γ".to_owned()) && !procedure.contains(&"τοπική".to_owned()));
    }

    #[test]
    fn snippets_have_one_cursor_and_parse_in_context() {
        for snippet in SNIPPETS {
            assert_eq!(
                snippet.text.matches("⟪cursor⟫").count(),
                1,
                "{}",
                snippet.label
            );
            let text = snippet.text.replace("⟪cursor⟫", "");
            let source = match snippet.label {
                "ΠΡΟΓΡΑΜΜΑ" => text,
                "ΣΤΑΘΕΡΕΣ" | "ΜΕΤΑΒΛΗΤΕΣ" => {
                    format!("ΠΡΟΓΡΑΜΜΑ P\n{text}\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
                }
                "ΑΚΕΡΑΙΕΣ" | "ΑΚΕΡΑΙΕΣ [vector]" | "ΠΡΑΓΜΑΤΙΚΕΣ [matrix]" =>
                {
                    format!("ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\n{text}\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")
                }
                "ΣΥΝΑΡΤΗΣΗ" | "ΔΙΑΔΙΚΑΣΙΑ" => {
                    format!("ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\n{text}")
                }
                _ => format!(
                    "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, i\nΑΡΧΗ\n{text}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
                ),
            };
            assert!(
                potoo_glossa_interpreter::parse(&source).is_ok(),
                "{}: {source}",
                snippet.label
            );
        }
    }
}

pub(crate) static ADAPTER: CompletionAdapter = CompletionAdapter {
    fold: str::to_uppercase,
    insertion: Some(insertion),
    ..CompletionAdapter::new(catalog, identifiers_at)
};

// Preserve the rest of an existing statement when completing its keyword.
fn insertion(
    source: &str,
    start: usize,
    cursor: usize,
    item: &CompletionItem,
) -> (usize, String, usize) {
    let chars: Vec<char> = source.chars().collect();
    let end = word_end(&chars, cursor);
    let has_statement = chars[end..]
        .iter()
        .take_while(|c| **c != '\n')
        .any(|c| !c.is_whitespace());
    if item.kind == CompletionKind::Snippet && has_statement {
        let word = item
            .insert_text
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_owned();
        let offset = word.chars().count();
        return (end, word, offset);
    }
    let indent: String = chars[..start.min(chars.len())]
        .iter()
        .rev()
        .take_while(|c| **c != '\n')
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let offset = item
        .cursor_offset
        .unwrap_or_else(|| item.insert_text.chars().count());
    let before: String = item.insert_text.chars().take(offset).collect();
    let extra = before.matches('\n').count() * indent.chars().count();
    (
        end,
        item.insert_text.replace('\n', &format!("\n{indent}")),
        offset + extra,
    )
}

#[cfg(test)]
mod insertion_tests {
    use super::*;

    #[test]
    fn glossa_completion_preserves_existing_statement_and_replaces_word_suffix() {
        let source = "  ΓΡΑΨΕ 'α!β'";
        let item = CompletionItem {
            label: "ΓΡΑΨΕ".into(),
            insert_text: "ΓΡΑΨΕ x".into(),
            detail: String::new(),
            kind: CompletionKind::Snippet,
            cursor_offset: Some(6),
        };
        let (end, text, cursor) = insertion(source, 2, 5, &item);
        let chars: Vec<_> = source.chars().collect();
        let remainder: String = chars[end..].iter().collect();
        assert_eq!(end, 7);
        assert_eq!(text, "ΓΡΑΨΕ");
        assert_eq!(cursor, 5);
        assert_eq!(format!("  {text}{remainder}"), source);
    }

    #[test]
    fn glossa_multiline_snippets_keep_indentation_and_character_cursor() {
        let item = CompletionItem {
            label: "ΑΝ".into(),
            insert_text: "ΑΝ x\n  ΓΡΑΨΕ x\nΤΕΛΟΣ_ΑΝ".into(),
            detail: String::new(),
            kind: CompletionKind::Snippet,
            cursor_offset: Some(3),
        };
        let (end, text, cursor) = insertion("  ΑΝ", 2, 4, &item);
        assert_eq!(end, 4);
        assert_eq!(text, "ΑΝ x\n    ΓΡΑΨΕ x\n  ΤΕΛΟΣ_ΑΝ");
        assert_eq!(cursor, 3);
    }
}
