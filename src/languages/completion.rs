use super::model::Language;
use crate::features::source::RegionKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompletionKind {
    Keyword,
    Function,
    Library,
    Member,
    Snippet,
    Identifier,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompletionItem {
    pub(crate) label: String,
    pub(crate) insert_text: String,
    pub(crate) detail: String,
    pub(crate) kind: CompletionKind,
    pub(crate) cursor_offset: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CompletionSnippet {
    pub(crate) label: &'static str,
    pub(crate) text: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CompletionCatalog {
    pub(crate) keywords: &'static [&'static str],
    pub(crate) functions: &'static [&'static str],
    pub(crate) snippets: &'static [CompletionSnippet],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CompletionAdapter {
    pub(crate) catalog: fn() -> CompletionCatalog,
    pub(crate) fold: fn(&str) -> String,
    pub(crate) insertion: Option<fn(&str, usize, usize, &CompletionItem) -> (usize, String, usize)>,
    pub(crate) wrap_selection: bool,
    pub(crate) library_import_context: Option<fn(&[char], usize) -> Option<LibraryImportContext>>,
    pub(crate) libraries: Option<fn() -> &'static [&'static str]>,
    pub(crate) library_members: Option<fn(&str, usize, &str) -> &'static [&'static str]>,
    pub(crate) declared_identifiers: fn(&str, usize) -> Vec<String>,
    pub(crate) cancellable_identifiers:
        Option<fn(&str, usize, &dyn Fn() -> bool) -> Option<Vec<String>>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryImportContext {
    pub(crate) start: usize,
    pub(crate) prefix: String,
    pub(crate) needs_quote: bool,
    pub(crate) detail: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CursorLexicalContext {
    pub(crate) in_comment: bool,
    pub(crate) in_string: bool,
}

impl CompletionAdapter {
    pub(crate) const fn new(
        catalog: fn() -> CompletionCatalog,
        declared_identifiers: fn(&str, usize) -> Vec<String>,
    ) -> Self {
        Self {
            catalog,
            declared_identifiers,
            cancellable_identifiers: None,
            fold: str::to_lowercase,
            insertion: None,
            wrap_selection: false,
            library_import_context: None,
            libraries: None,
            library_members: None,
        }
    }
}

const EMPTY_CATALOG: CompletionCatalog = CompletionCatalog {
    keywords: &[],
    functions: &[],
    snippets: &[],
};

pub(crate) fn is_available(language: Language) -> bool {
    language.profile().completion.is_some()
}

pub(crate) fn catalog(language: Language) -> CompletionCatalog {
    language
        .profile()
        .completion
        .map_or(EMPTY_CATALOG, |adapter| (adapter.catalog)())
}

#[cfg(test)]
pub(crate) fn cursor_lexical_context(
    language: Language,
    source: &str,
    cursor: usize,
) -> CursorLexicalContext {
    let end = source
        .char_indices()
        .nth(cursor)
        .map_or(source.len(), |(i, _)| i);
    cursor_lexical_context_for_prefix(language, &source[..end])
}

#[cfg(test)]
pub(crate) fn cursor_lexical_context_for_prefix(
    language: Language,
    prefix: &str,
) -> CursorLexicalContext {
    cancellable_cursor_lexical_context(language, prefix, &|| false).unwrap_or_default()
}

pub(crate) fn cancellable_cursor_lexical_context(
    language: Language,
    prefix: &str,
    cancelled: &dyn Fn() -> bool,
) -> Option<CursorLexicalContext> {
    use crate::languages::source_cache::SourceCache;
    static CACHE: SourceCache<Language, CursorLexicalContext> = SourceCache::new();
    CACHE.get_or_compute(language, prefix, cancelled, || {
        let regions = (language.profile().editor_regions)(prefix, cancelled)?;
        let mut context = CursorLexicalContext::default();
        let end = prefix.chars().count();
        for region in regions {
            if region.range.end == end && !region.closed {
                context.in_comment = region.kind == RegionKind::Comment;
                context.in_string = region.kind == RegionKind::Literal;
            }
        }
        Some(context)
    })
}

pub(crate) fn library_import_context(
    language: Language,
    chars: &[char],
    cursor: usize,
) -> Option<LibraryImportContext> {
    language.profile().completion?.library_import_context?(chars, cursor)
}

pub(crate) fn libraries(language: Language) -> &'static [&'static str] {
    language
        .profile()
        .completion
        .and_then(|adapter| adapter.libraries)
        .map_or(&[], |libraries| libraries())
}

pub(crate) fn library_members(
    language: Language,
    source: &str,
    cursor: usize,
    owner: &str,
) -> &'static [&'static str] {
    language
        .profile()
        .completion
        .and_then(|adapter| adapter.library_members)
        .map_or(&[], |members| members(source, cursor, owner))
}

pub(crate) fn current_word(chars: &[char], cursor: usize) -> (usize, String) {
    current_word_for(chars, cursor, is_identifier_char)
}

pub(crate) fn current_word_for(
    chars: &[char],
    cursor: usize,
    identifier_char: fn(char) -> bool,
) -> (usize, String) {
    let mut start = cursor;
    while start > 0 && identifier_char(chars[start - 1]) {
        start -= 1;
    }
    (start, chars[start..cursor].iter().collect())
}

pub(crate) fn is_identifier_char(character: char) -> bool {
    character == '_' || character.is_alphanumeric()
}

pub(crate) fn dot_context(chars: &[char], cursor: usize) -> Option<(String, String)> {
    let (word_start, prefix) = current_word(chars, cursor);
    if word_start == 0 || chars[word_start - 1] != '.' {
        return None;
    }
    let owner_end = word_start - 1;
    let mut owner_start = owner_end;
    while owner_start > 0 && is_identifier_char(chars[owner_start - 1]) {
        owner_start -= 1;
    }
    (owner_start < owner_end).then(|| (chars[owner_start..owner_end].iter().collect(), prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn identifiers(language: Language, source: &str) -> Vec<String> {
        (language.profile().completion.unwrap().declared_identifiers)(source, 0)
    }

    #[test]
    fn profiles_expose_completion_and_snippets() {
        for language in [Language::PseInt, Language::Sl, Language::ApCsp] {
            assert!(is_available(language));
            let catalog = catalog(language);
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
            identifiers(
                Language::PseInt,
                "Definir nota, suma Como Real\nDimension notas[5]\n// Definir falso Como Entero"
            ),
            ["nota", "suma", "notas"]
        );
        assert_eq!(
            identifiers(
                Language::Sl,
                "var\nnota: numerico\nsubrutina sumar(a: numerico, b: numerico)\ninicio\nnota = 2\nimprimir(\"falso: texto\")"
            ),
            ["nota", "sumar", "a", "b"]
        );
        assert_eq!(identifiers(Language::Sl, "x, y: numerico"), ["x", "y"]);
        assert_eq!(
            identifiers(Language::PseInt, "Funcion resultado <- sumar(a, b)"),
            ["resultado", "sumar", "a", "b"]
        );
        assert_eq!(
            identifiers(
                Language::ApCsp,
                "score ← 1\nPROCEDURE add(a, b) {\nDISPLAY(\"fake ← 2\")\n}\n// other ← 3"
            ),
            ["a", "add", "b", "score"]
        );
    }

    #[test]
    fn suppresses_completion_in_comments_and_strings() {
        assert!(cursor_lexical_context(Language::ApCsp, "DISPLAY(\"// text", 100).in_string);
        assert!(cursor_lexical_context(Language::ApCsp, "si x { // comment", 100).in_comment);
        assert!(!cursor_lexical_context(Language::ApCsp, "si x {\n", 100).in_comment);
    }

    #[test]
    fn snippets_are_accepted_by_the_language_parsers() {
        for (snippet, replacement) in
            catalog(Language::PseInt)
                .snippets
                .iter()
                .zip(["Verdadero", "Verdadero", "i", "x", "1"])
        {
            let body = snippet.text.replace("⟪cursor⟫", replacement);
            let source = format!("Algoritmo Prueba\n{body}\nFinAlgoritmo");
            assert!(potoo_pseint_interpreter::check(&source).is_ok(), "{source}");
        }
        for (snippet, replacement) in catalog(Language::Sl)
            .snippets
            .iter()
            .zip(["TRUE", "TRUE", "1", "x"])
        {
            let body = snippet.text.replace("⟪cursor⟫", replacement);
            let source = format!("programa prueba\nvar\nx: numerico\ninicio\n{body}\nfin");
            assert!(potoo_sl_interpreter::parse(&source).is_ok(), "{source}");
        }
        for (snippet, replacement) in catalog(Language::ApCsp)
            .snippets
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
    #[test]
    fn extracts_native_identifiers_for_each_language() {
        assert_eq!(
            identifiers(Language::Cambridge, "DECLARE count : INTEGER\ncount <- 1"),
            ["count"]
        );
        assert_eq!(
            identifiers(
                Language::AlgoBox,
                crate::languages::algobox::examples::SAMPLE
            ),
            ["indice", "nombresaisi", "somme"]
        );
        assert_eq!(
            identifiers(Language::Lse, "10 S <- 0\n20 N <- 1"),
            ["S", "N"]
        );
        assert_eq!(
            identifiers(
                Language::Glossa,
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: α, β\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
            ),
            ["α", "β"]
        );
    }

    #[test]
    fn editor_lexers_keep_comments_and_literals_out_of_completion() {
        for language in Language::ALL {
            let (literal, comment) = match language {
                Language::Glossa => ("'α''!x", "! ("),
                Language::Lse => ("'α''*x", "?10 * ("),
                Language::Potigol => ("\"á #", "# ("),
                Language::Visualg => ("\"a\"\"ç", "// ("),
                _ => ("\"á //", "// ("),
            };
            assert!(
                cursor_lexical_context(language, literal, 100).in_string,
                "{language:?}"
            );
            assert!(
                cursor_lexical_context(language, comment, 100).in_comment,
                "{language:?}"
            );
            assert_eq!(
                cursor_lexical_context(language, "\"abc\" ", 100),
                CursorLexicalContext::default()
            );
        }
        for (language, comment) in [(Language::Calango, "/*á"), (Language::Portugol, "/*α")] {
            assert!(cursor_lexical_context(language, comment, 100).in_comment);
            assert!(!cursor_lexical_context(language, &format!("{comment}*/"), 100).in_comment);
        }
        assert!(!cursor_lexical_context(Language::Potigol, "x // 2", 100).in_comment);
        assert!(!cursor_lexical_context(Language::Lse, "10 x * 2", 100).in_comment);
    }

    #[test]
    fn handles_comments_and_doubled_quotes() {
        assert!(cursor_lexical_context(Language::Glossa, "ΓΡΑΨΕ 'α!β' ! note", 100).in_comment);
        assert!(cursor_lexical_context(Language::Lse, "10 * note", 100).in_comment);
        assert!(!cursor_lexical_context(Language::Lse, "10 AFFICHER 'a*b'", 100).in_comment);
    }
}
