mod provider;
mod suggestions;

#[cfg(test)]
mod performance_tests;

use std::ops::Range;

use crate::languages::completion::{CompletionItem, CompletionKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompletionResult {
    pub(crate) items: Vec<CompletionItem>,
    pub(crate) replace_range: Range<usize>,
    pub(crate) append_closing_quote: bool,
}

pub(crate) use provider::Provider;
#[cfg(test)]
pub(crate) use suggestions::suggestions;

#[cfg(test)]
mod tests {
    use super::{CompletionKind, suggestions};
    use crate::languages::model::Language;

    #[test]
    fn line_context_matches_unicode_character_positions() {
        for source in ["", "abc\ndef\n", "aé🙂\r\nβx\nlast", "abc🙂tail"] {
            let all: Vec<_> = source.chars().collect();
            for requested in (0..=all.len() + 2).chain([usize::MAX]) {
                let (line, cursor, start, byte) =
                    super::suggestions::completion_line(source, requested);
                let expected = requested.min(all.len());
                assert_eq!(start + cursor, expected);
                assert_eq!(source[..byte].chars().count(), expected);
                assert_eq!(line, all[start..start + line.len()]);
                assert_eq!(
                    start,
                    all[..expected]
                        .iter()
                        .rposition(|c| *c == '\n')
                        .map_or(0, |i| i + 1)
                );
            }
        }
    }

    #[test]
    fn completion_preserves_global_character_offsets_on_later_lines() {
        let source = "// 🐦 é\ninclua biblioteca Mat";
        let result = suggestions(Language::Portugol, source, source.chars().count(), true).unwrap();
        assert_eq!(
            result.replace_range.start,
            "// 🐦 é\ninclua biblioteca ".chars().count()
        );
        assert_eq!(result.replace_range.end, source.chars().count());
        let source = "// 🐦 é\nMatematica.sq";
        let result = suggestions(Language::Portugol, source, source.chars().count(), true);
        assert!(result.is_none());
        let source = "// 🐦 é\nDECLARE Alpha : INTEGER\nAl";
        let result = suggestions(Language::Cambridge, source, usize::MAX, false).unwrap();
        assert_eq!(
            result.replace_range,
            source.chars().count() - 2..source.chars().count()
        );
        assert!(result.items.iter().any(|item| item.label == "Alpha"));
    }

    #[test]
    fn all_completion_catalog_entries_are_reachable() {
        for language in Language::ALL {
            let adapter = language.profile().completion.expect("completion adapter");
            let catalog = (adapter.catalog)();
            let result = suggestions(language, "", 0, true).expect("manual completion");
            for label in catalog
                .keywords
                .iter()
                .copied()
                .chain(catalog.functions.iter().copied())
                .chain(catalog.snippets.iter().map(|snippet| snippet.label))
            {
                assert!(
                    result
                        .items
                        .iter()
                        .any(|item| (adapter.fold)(&item.label) == (adapter.fold)(label)),
                    "{language:?}: missing completion {label}"
                );
            }
        }
    }

    #[test]
    fn completion_preserves_identifier_order_and_filters_before_presentation() {
        let source =
            "DECLARE Alpha : INTEGER\nDECLARE Beta : INTEGER\nDECLARE Alpine : INTEGER\nAl";
        let result =
            suggestions(Language::Cambridge, source, source.chars().count(), false).unwrap();
        let identifiers: Vec<_> = result
            .items
            .iter()
            .filter(|item| item.kind == CompletionKind::Identifier)
            .map(|item| item.label.as_str())
            .collect();
        assert_eq!(identifiers, ["Alpha", "Alpine"]);
        assert!(
            result
                .items
                .iter()
                .all(|item| item.label.to_lowercase().starts_with("al"))
        );
    }

    #[test]
    fn glossa_completion_matches_final_sigma_in_either_case() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: κόσμος\nΑΡΧΗ\nΚΌΣ";
        let result = suggestions(Language::Glossa, source, source.chars().count(), false).unwrap();
        assert!(result.items.iter().any(|item| item.label == "κόσμος"));
    }

    #[test]
    fn offers_completion_for_pseint_sl_and_ap_csp() {
        for (language, source, expected) in [
            (Language::PseInt, "Definir nota Como Real\nno", "nota"),
            (Language::Sl, "nota: numerico\nno", "nota"),
            (Language::ApCsp, "score ← 1\nsc", "score"),
        ] {
            let cursor = source.chars().count();
            let result = suggestions(language, source, cursor, false).unwrap();
            assert!(
                result.items.iter().any(|item| {
                    item.label == expected && item.kind == CompletionKind::Identifier
                })
            );
            assert_eq!(result.replace_range, cursor - 2..cursor);
        }
        for (language, prefix, expected) in [
            (Language::PseInt, "mi", "Mientras"),
            (Language::Sl, "mie", "mientras"),
            (Language::ApCsp, "dis", "DISPLAY"),
        ] {
            let result = suggestions(language, prefix, prefix.chars().count(), false).unwrap();
            assert!(result.items.iter().any(|item| item.label == expected));
        }
    }

    #[test]
    fn glossa_snippet_uses_character_cursor_and_replaces_greek_prefix() {
        let source = "αβ\nΓΡΑ";
        let end = source.chars().count();
        let result = suggestions(Language::Glossa, source, end, false).unwrap();
        let item = result
            .items
            .iter()
            .find(|item| item.label == "ΓΡΑΨΕ")
            .unwrap();
        assert_eq!(item.kind, CompletionKind::Snippet);
        assert_eq!(result.replace_range, end - 3..end);
        assert_eq!(item.insert_text, "ΓΡΑΨΕ x");
        assert_eq!(item.cursor_offset, Some("ΓΡΑΨΕ ".chars().count()));
        for source in ["ΓΡΑΨΕ 'ΓΡΑ", "! ΓΡΑ"] {
            assert!(suggestions(Language::Glossa, source, source.chars().count(), true).is_none());
        }
    }

    #[test]
    fn suggests_jerimum_in_potigol_import_and_uses_character_offsets() {
        let source = "escreva \"Olá\"\nuse \"jer";
        let cursor = source.chars().count();
        let result = suggestions(Language::Potigol, source, cursor, false)
            .expect("an open Potigol import should show library suggestions");

        assert!(result.items.iter().any(|item| item.label == "jerimum"));
        assert_eq!(result.replace_range, cursor - 3..cursor);
    }

    #[test]
    fn suggests_portugol_libraries_after_the_include_keyword() {
        let source = "inclua biblioteca Mat";
        let result = suggestions(Language::Portugol, source, source.chars().count(), false)
            .expect("the Portugol library context should show suggestions");

        assert!(result.items.iter().any(|item| item.label == "Matematica"));
        assert!(
            result
                .items
                .iter()
                .all(|item| item.kind == CompletionKind::Library)
        );
    }

    #[test]
    fn suggests_library_members_after_a_declared_alias() {
        let source = "inclua biblioteca Matematica --> m\nm.po";
        let result = suggestions(Language::Portugol, source, source.chars().count(), false)
            .expect("an imported library alias should show its members");

        assert!(result.items.iter().any(|item| item.label == "potencia"));
        assert!(
            result
                .items
                .iter()
                .all(|item| item.kind == CompletionKind::Member)
        );
    }

    #[test]
    fn suggests_runtime_members_only_after_the_potigol_library_import() {
        let source = "use \"jerimum\"\njogo.in";
        let result = suggestions(Language::Potigol, source, source.chars().count(), false)
            .expect("an imported Jerimum module should show its members");

        assert!(result.items.iter().any(|item| item.label == "iniciar"));
        assert!(
            result
                .items
                .iter()
                .all(|item| item.kind == CompletionKind::Member)
        );
    }

    #[test]
    fn suggests_default_functions_without_an_import_directive() {
        let source = "ab";
        let result = suggestions(Language::GPortugol, source, source.chars().count(), false)
            .expect("G-Portugol base.gpt functions are available by default");

        assert!(result.items.iter().any(|item| item.label == "absoluto"));
        assert!(
            result
                .items
                .iter()
                .all(|item| item.kind == CompletionKind::Function)
        );
    }

    #[test]
    fn does_not_suggest_an_unsupported_visualg_library_import() {
        let source = "inclua biblioteca ";
        assert!(suggestions(Language::Visualg, source, source.chars().count(), false).is_none());
    }

    #[test]
    fn does_not_suggest_inside_a_potigol_comment() {
        let source = "# escreva";
        assert!(suggestions(Language::Potigol, source, source.chars().count(), true).is_none());
    }

    #[test]
    fn does_not_suggest_inside_an_ordinary_string() {
        let source = "escreva \"escreva\"";
        let cursor = source.chars().count() - 1;
        assert!(suggestions(Language::Potigol, source, cursor, true).is_none());
    }

    #[test]
    fn offers_a_language_specific_snippet_when_opened_manually() {
        let result = suggestions(Language::Portugol, "", 0, true)
            .expect("manual completion should offer snippets without a prefix");

        assert!(
            result
                .items
                .iter()
                .any(|item| item.label == "programa · estrutura inicial")
        );
    }
}
