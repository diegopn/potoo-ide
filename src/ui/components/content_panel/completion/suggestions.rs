use super::*;
use crate::languages::{completion as language_completion, model::Language};
use std::sync::OnceLock;

const SNIPPET_CURSOR: &str = "⟪cursor⟫";

// Context helpers only need the current line. Keep offsets in Unicode scalar
// units for the editor without allocating a character vector for the document.
pub(super) fn completion_line(source: &str, cursor: usize) -> (Vec<char>, usize, usize, usize) {
    let candidate = cursor.min(source.len());
    let (byte, cursor) = if source.as_bytes()[..candidate].is_ascii() {
        (candidate, candidate)
    } else {
        source.char_indices().nth(cursor).map_or_else(
            || (source.len(), source.chars().count()),
            |(byte, _)| (byte, cursor),
        )
    };
    let start = source[..byte].rfind('\n').map_or(0, |index| index + 1);
    let end = source[byte..]
        .find('\n')
        .map_or(source.len(), |index| byte + index);
    let local_cursor = source[start..byte].chars().count();
    (
        source[start..end].chars().collect(),
        local_cursor,
        cursor - local_cursor,
        byte,
    )
}

pub(super) fn completion_word(
    language: Language,
    chars: &[char],
    cursor: usize,
    manual: bool,
) -> Option<(usize, String)> {
    let (start, prefix) =
        language_completion::current_word_for(chars, cursor, language.profile().identifier_char);
    if !manual
        && prefix.chars().nth(1).is_none()
        && language_completion::library_import_context(language, chars, cursor).is_none()
        && language_completion::dot_context(chars, cursor).is_none()
    {
        return None;
    }
    Some((start, prefix))
}

#[cfg(test)]
pub(crate) fn suggestions(
    language: Language,
    source: &str,
    cursor_offset: usize,
    manual: bool,
) -> Option<CompletionResult> {
    suggestions_cancellable(language, source, cursor_offset, manual, &|| false)
}

pub(super) fn suggestions_cancellable(
    language: Language,
    source: &str,
    cursor_offset: usize,
    manual: bool,
    cancelled: &dyn Fn() -> bool,
) -> Option<CompletionResult> {
    if cancelled() {
        return None;
    }
    let adapter = language.profile().completion?;
    let (chars, cursor, line_start, cursor_byte) = completion_line(source, cursor_offset);
    let (word_start, prefix) = completion_word(language, &chars, cursor, manual)?;
    let lexical_context = language_completion::cancellable_cursor_lexical_context(
        language,
        &source[..cursor_byte],
        cancelled,
    )?;
    if cancelled() || lexical_context.in_comment {
        return None;
    }

    let mut replace_range = line_start + word_start..line_start + cursor;
    let mut candidates = Candidates::default();

    if let Some(context) = language_completion::library_import_context(language, &chars, cursor) {
        replace_range = line_start + context.start..line_start + cursor;
        for library in language_completion::libraries(language) {
            push_item(
                &mut candidates,
                library,
                library,
                CompletionKind::Library,
                context.detail,
                None,
            );
        }
        return filtered_result(
            candidates,
            context.prefix,
            replace_range,
            context.needs_quote,
            true,
            language,
        );
    }

    if lexical_context.in_string {
        return None;
    }

    if let Some((owner, member_prefix)) = language_completion::dot_context(&chars, cursor) {
        let members =
            language_completion::library_members(language, source, line_start + cursor, &owner);
        if !members.is_empty() {
            for member in members {
                push_item(
                    &mut candidates,
                    member,
                    member,
                    CompletionKind::Member,
                    &format!("Membro de {owner}"),
                    None,
                );
            }
            return filtered_result(
                candidates,
                member_prefix,
                replace_range,
                false,
                true,
                language,
            );
        }
    }

    if !manual && prefix.chars().count() < 2 {
        return None;
    }

    let fold = language.profile().completion?.fold;
    let folded_prefix = fold(&prefix);
    for (label, item) in catalog_items(language) {
        if label.starts_with(&folded_prefix) && candidates.labels.insert(item.label.clone()) {
            candidates.items.push(item.clone());
        }
    }
    if cancelled() {
        return None;
    }
    let identifiers = match adapter.cancellable_identifiers {
        Some(identifiers) => identifiers(source, line_start + cursor, cancelled)?,
        None => (adapter.declared_identifiers)(source, line_start + cursor),
    };
    if cancelled() {
        return None;
    }
    for identifier in identifiers {
        if fold(&identifier).starts_with(&folded_prefix) {
            push_item(
                &mut candidates,
                &identifier,
                &identifier,
                CompletionKind::Identifier,
                "Declarado neste arquivo",
                None,
            );
        }
    }

    filtered_result(candidates, prefix, replace_range, false, manual, language)
}

// Derive this index from the active interpreter catalog on first use.
fn catalog_items(language: Language) -> &'static [(String, CompletionItem)] {
    static CATALOGS: [OnceLock<Vec<(String, CompletionItem)>>; Language::ALL.len()] =
        [const { OnceLock::new() }; Language::ALL.len()];
    let index = Language::ALL
        .iter()
        .position(|candidate| *candidate == language)
        .expect("registered language");
    CATALOGS[index].get_or_init(|| {
        let catalog = language_completion::catalog(language);
        let fold = language
            .profile()
            .completion
            .expect("completion adapter")
            .fold;
        let mut candidates = Candidates::default();
        for keyword in language.keywords().iter().chain(catalog.keywords.iter()) {
            if !catalog.functions.contains(keyword)
                && !catalog
                    .snippets
                    .iter()
                    .any(|snippet| snippet.label.eq_ignore_ascii_case(keyword))
            {
                let kind = CompletionKind::Keyword;
                push_item(
                    &mut candidates,
                    keyword,
                    keyword,
                    kind,
                    description_for_kind(kind),
                    None,
                );
            }
        }
        for function in catalog.functions {
            if !catalog
                .snippets
                .iter()
                .any(|snippet| snippet.label.eq_ignore_ascii_case(function))
            {
                let kind = CompletionKind::Function;
                push_item(
                    &mut candidates,
                    function,
                    function,
                    kind,
                    description_for_kind(kind),
                    None,
                );
            }
        }
        for snippet in catalog.snippets {
            if let Some(marker) = snippet.text.find(SNIPPET_CURSOR) {
                push_item(
                    &mut candidates,
                    snippet.label,
                    &snippet.text.replace(SNIPPET_CURSOR, ""),
                    CompletionKind::Snippet,
                    "Snippet de código",
                    Some(snippet.text[..marker].chars().count()),
                );
            }
        }
        candidates
            .items
            .into_iter()
            .map(|item| (fold(&item.label), item))
            .collect()
    })
}

fn filtered_result(
    candidates: Candidates,
    prefix: String,
    replace_range: Range<usize>,
    append_closing_quote: bool,
    contextual: bool,
    language: Language,
) -> Option<CompletionResult> {
    let fold = language.profile().completion?.fold;
    let folded_prefix = fold(&prefix);
    let items: Vec<_> = candidates
        .items
        .into_iter()
        .filter(|item| fold(&item.label).starts_with(&folded_prefix))
        .collect();
    if items.is_empty() || (!contextual && folded_prefix.chars().count() < 2) {
        return None;
    }
    Some(CompletionResult {
        items,
        replace_range,
        append_closing_quote,
    })
}

#[derive(Default)]
struct Candidates {
    items: Vec<CompletionItem>,
    labels: std::collections::HashSet<String>,
}

fn push_item(
    items: &mut Candidates,
    label: &str,
    insert_text: &str,
    kind: CompletionKind,
    detail: &str,
    cursor_offset: Option<usize>,
) {
    if !items.labels.insert(label.to_owned()) {
        return;
    }
    items.items.push(CompletionItem {
        label: label.to_owned(),
        insert_text: insert_text.to_owned(),
        detail: detail.to_owned(),
        kind,
        cursor_offset,
    });
}

fn description_for_kind(kind: CompletionKind) -> &'static str {
    match kind {
        CompletionKind::Keyword => "Palavra-chave",
        CompletionKind::Function => "Função disponível nesta linguagem",
        CompletionKind::Library => "Biblioteca disponível nesta linguagem",
        CompletionKind::Member => "Membro de biblioteca",
        CompletionKind::Snippet => "Snippet de código",
        CompletionKind::Identifier => "Declarado neste arquivo",
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn cached_catalog_preserves_items_and_order_for_every_language() {
        for language in Language::ALL {
            let catalog = language_completion::catalog(language);
            let fold = language.profile().completion.unwrap().fold;
            let mut expected = Candidates::default();
            for keyword in language.keywords().iter().chain(catalog.keywords.iter()) {
                if !catalog.functions.contains(keyword)
                    && !catalog
                        .snippets
                        .iter()
                        .any(|snippet| snippet.label.eq_ignore_ascii_case(keyword))
                {
                    push_item(
                        &mut expected,
                        keyword,
                        keyword,
                        CompletionKind::Keyword,
                        "Palavra-chave",
                        None,
                    );
                }
            }
            for function in catalog.functions {
                if !catalog
                    .snippets
                    .iter()
                    .any(|snippet| snippet.label.eq_ignore_ascii_case(function))
                {
                    push_item(
                        &mut expected,
                        function,
                        function,
                        CompletionKind::Function,
                        "Função disponível nesta linguagem",
                        None,
                    );
                }
            }
            for snippet in catalog.snippets {
                if let Some(marker) = snippet.text.find(SNIPPET_CURSOR) {
                    push_item(
                        &mut expected,
                        snippet.label,
                        &snippet.text.replace(SNIPPET_CURSOR, ""),
                        CompletionKind::Snippet,
                        "Snippet de código",
                        Some(snippet.text[..marker].chars().count()),
                    );
                }
            }
            let cached = catalog_items(language);
            assert_eq!(cached.len(), expected.items.len(), "{language:?}");
            for ((folded, actual), expected) in cached.iter().zip(expected.items) {
                assert_eq!(folded, &fold(&expected.label), "{language:?}");
                assert_eq!(actual, &expected, "{language:?}");
            }
        }
    }
}
