mod positions;

use positions::Positions;
use std::ops::Range;
use std::path::PathBuf;

use crate::languages::model::Language;
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiagnosticSeverity {
    Error,
    Warning,
    #[allow(dead_code)]
    Information,
    Hint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiagnosticCategory {
    Lexical,
    Syntax,
    Type,
    Runtime,
    StaticAnalysis,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EditorDiagnostic {
    pub(crate) document_id: u64,
    pub(crate) source_name: String,
    pub(crate) source_path: Option<PathBuf>,
    pub(crate) language: Language,
    pub(crate) severity: DiagnosticSeverity,
    pub(crate) category: DiagnosticCategory,
    pub(crate) message: String,
    pub(crate) offset: usize,
    pub(crate) range: Option<Range<usize>>,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AnalysisIdentity {
    pub(crate) generation: u64,
    pub(crate) document_id: u64,
    pub(crate) revision: u64,
    pub(crate) language: Language,
}

pub(crate) fn is_current_analysis(
    result: AnalysisIdentity,
    generation: u64,
    active_document_id: u64,
    revision: u64,
    language: Language,
) -> bool {
    result.generation == generation
        && result.document_id == active_document_id
        && result.revision == revision
        && result.language == language
}

#[cfg(test)]
pub(crate) fn byte_offset_to_char_offset(source: &str, byte_offset: usize) -> Option<usize> {
    Some(source.get(..byte_offset)?.chars().count())
}

pub(crate) fn line_column_to_char_offset(source: &str, line: usize, column: usize) -> usize {
    let (mut current_line, mut current_column, mut offset) = (1, 1, 0);
    for character in source.chars() {
        if current_line == line && current_column == column {
            return offset;
        }
        offset += 1;
        if character == '\n' {
            current_line += 1;
            current_column = 1;
        } else {
            current_column += 1;
        }
    }
    offset
}

#[cfg(test)]
pub(crate) fn analyze(
    document_id: u64,
    source_name: &str,
    source_path: Option<&std::path::Path>,
    language: Language,
    source: &str,
) -> Vec<EditorDiagnostic> {
    analyze_cancellable(
        document_id,
        source_name,
        source_path,
        language,
        source,
        || false,
    )
    .unwrap_or_default()
}

pub(crate) fn analyze_cancellable(
    document_id: u64,
    source_name: &str,
    source_path: Option<&std::path::Path>,
    language: Language,
    source: &str,
    cancelled: impl Fn() -> bool,
) -> Option<Vec<EditorDiagnostic>> {
    if cancelled() {
        return None;
    }
    // Interpreter parsers may be synchronous. Check again as soon as they return.
    let raw = language_diagnostics(language, source);
    if cancelled() {
        return None;
    }
    let first_syntax = raw
        .iter()
        .find(|diagnostic| diagnostic.kind == SourceDiagnosticKind::Syntax)
        .cloned();
    let mut diagnostics = Vec::with_capacity(raw.len());
    if !raw.is_empty() {
        let positions = Positions::new_cancellable(source, &cancelled)?;
        for diagnostic in raw {
            if cancelled() {
                return None;
            }
            diagnostics.push(from_source_diagnostic(
                document_id,
                source_name,
                source_path,
                language,
                source,
                &positions,
                diagnostic,
            ));
        }
    }
    if cancelled() {
        return None;
    }
    normalize_parser_syntax_location(language, source, &mut diagnostics, first_syntax, &cancelled);
    if cancelled() {
        return None;
    }

    Some(diagnostics)
}

fn language_diagnostics(language: Language, source: &str) -> Vec<SourceDiagnostic> {
    (language.profile().diagnostics)(source)
}

fn from_source_diagnostic(
    document_id: u64,
    source_name: &str,
    source_path: Option<&std::path::Path>,
    language: Language,
    source: &str,
    positions: &Positions<'_>,
    diagnostic: SourceDiagnostic,
) -> EditorDiagnostic {
    let (severity, category) = match diagnostic.kind {
        SourceDiagnosticKind::Lexical => (DiagnosticSeverity::Error, DiagnosticCategory::Lexical),
        SourceDiagnosticKind::Syntax => (DiagnosticSeverity::Error, DiagnosticCategory::Syntax),
        SourceDiagnosticKind::Type => (DiagnosticSeverity::Error, DiagnosticCategory::Type),
        SourceDiagnosticKind::Runtime => (DiagnosticSeverity::Error, DiagnosticCategory::Runtime),
        SourceDiagnosticKind::StaticAnalysis => (
            DiagnosticSeverity::Warning,
            DiagnosticCategory::StaticAnalysis,
        ),
    };
    let span = diagnostic.byte_range.and_then(|range| {
        Some((
            positions.byte_to_char(range.start)?,
            positions.byte_to_char(range.end)?,
        ))
    });
    let (offset, range) = match span {
        Some((start, end)) => (start, (end > start).then_some(start..end)),
        None => (
            positions.line_column(diagnostic.line, diagnostic.column),
            None,
        ),
    };
    EditorDiagnostic {
        document_id,
        source_name: source_name.to_owned(),
        source_path: source_path.map(PathBuf::from),
        language,
        severity,
        category,
        message: adapt_diagnostic_message(
            language,
            source,
            category,
            &diagnostic.message,
            diagnostic.line,
            diagnostic.column,
        ),
        offset,
        range,
        line: diagnostic.line,
        column: diagnostic.column,
    }
}

fn normalize_parser_syntax_location(
    language: Language,
    source: &str,
    diagnostics: &mut [EditorDiagnostic],
    original: Option<SourceDiagnostic>,
    cancelled: &dyn Fn() -> bool,
) {
    if !crate::languages::integration::for_language(language).normalize_syntax {
        return;
    }
    if !diagnostics
        .iter()
        .any(|diagnostic| diagnostic.category == DiagnosticCategory::Syntax)
    {
        return;
    }
    let Some(original) = original else {
        return;
    };
    let Some(editor_diagnostic) = diagnostics.iter_mut().find(|diagnostic| {
        diagnostic.category == DiagnosticCategory::Syntax
            && diagnostic.line == original.line
            && diagnostic.column == original.column
    }) else {
        return;
    };
    let Some(line_count) = original.line.checked_sub(1).filter(|&count| count != 0) else {
        return;
    };
    let mut prefix = String::new();
    let mut included = 0;
    for line in source.lines().take(line_count) {
        if included % 1024 == 0 && cancelled() {
            return;
        }
        prefix.push_str(line);
        prefix.push('\n');
        included += 1;
    }
    if included != line_count || cancelled() {
        return;
    }
    let Some(prefix_error) = first_parser_syntax_diagnostic(language, &prefix) else {
        return;
    };
    if cancelled() || prefix_error.message != original.message {
        return;
    }

    let location = if prefix_error.line <= line_count {
        Some((prefix_error.line, prefix_error.column))
    } else if prefix_error.line == line_count + 1 && prefix_error.column == 1 {
        last_code_location(source, language, line_count, cancelled)
    } else {
        None
    };
    let Some((line, column)) = location.filter(|(line, _)| *line < original.line) else {
        return;
    };

    // The same parser error in the source prefix means later lines only moved its reported token.
    editor_diagnostic.line = line;
    editor_diagnostic.column = column;
    editor_diagnostic.offset = line_column_to_char_offset(source, line, column);
    editor_diagnostic.range = None;
}

fn first_parser_syntax_diagnostic(language: Language, source: &str) -> Option<SourceDiagnostic> {
    language_diagnostics(language, source)
        .into_iter()
        .find(|diagnostic| diagnostic.kind == SourceDiagnosticKind::Syntax)
}

fn last_code_location(
    source: &str,
    language: Language,
    line_count: usize,
    cancelled: &dyn Fn() -> bool,
) -> Option<(usize, usize)> {
    if cancelled() {
        return None;
    }
    if let Some(location) = crate::languages::integration::for_language(language).last_code_location
    {
        return location(source, line_count);
    }
    for line in (1..=line_count).rev() {
        if cancelled() {
            return None;
        }
        if let Some(column) = code_column(&(language.profile().source_line_code)(source, line)) {
            return Some((line, column));
        }
    }
    None
}

fn code_column(code: &str) -> Option<usize> {
    code.chars()
        .position(|character| !character.is_whitespace())
        .map(|index| index + 1)
}

pub(crate) fn from_execution(
    document_id: u64,
    source_name: &str,
    source_path: Option<&std::path::Path>,
    language: Language,
    source: &str,
    diagnostics: &[crate::features::execution::ExecutionDiagnostic],
) -> Vec<EditorDiagnostic> {
    if diagnostics.is_empty() {
        return Vec::new();
    }
    let positions = Positions::new(source);
    diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let (line, column) = diagnostic.location?;
            let category = match diagnostic.kind {
                crate::features::execution::DiagnosticKind::Lexical => DiagnosticCategory::Lexical,
                crate::features::execution::DiagnosticKind::Syntax => DiagnosticCategory::Syntax,
                crate::features::execution::DiagnosticKind::Type => DiagnosticCategory::Type,
                crate::features::execution::DiagnosticKind::Runtime => DiagnosticCategory::Runtime,
            };
            Some(from_line_column(
                document_id,
                source_name,
                source_path,
                language,
                source,
                &positions,
                category,
                diagnostic.message.clone(),
                line,
                column,
            ))
        })
        .collect()
}

#[cfg(test)]
mod execution_location_tests {
    use super::*;
    use crate::features::execution::{DiagnosticKind, ExecutionDiagnostic};

    #[test]
    fn unlocated_execution_errors_do_not_mark_the_first_line() {
        let errors = [
            ExecutionDiagnostic {
                kind: DiagnosticKind::Runtime,
                message: "host failure".to_owned(),
                location: None,
            },
            ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: "syntax failure".to_owned(),
                location: Some((2, 2)),
            },
        ];
        let markers = from_execution(
            1,
            "test",
            None,
            Language::Portugol,
            "a
bc",
            &errors,
        );
        assert_eq!(markers.len(), 1);
        assert_eq!((markers[0].line, markers[0].column), (2, 2));
    }
}

fn from_line_column(
    document_id: u64,
    source_name: &str,
    source_path: Option<&std::path::Path>,
    language: Language,
    source: &str,
    positions: &Positions<'_>,
    category: DiagnosticCategory,
    message: String,
    line: usize,
    column: usize,
) -> EditorDiagnostic {
    EditorDiagnostic {
        document_id,
        source_name: source_name.to_owned(),
        source_path: source_path.map(PathBuf::from),
        language,
        severity: DiagnosticSeverity::Error,
        category,
        message: adapt_diagnostic_message(language, source, category, &message, line, column),
        offset: positions.line_column(line, column),
        range: None,
        line,
        column,
    }
}

pub(crate) fn adapt_diagnostic_message(
    language: Language,
    source: &str,
    category: DiagnosticCategory,
    message: &str,
    line: usize,
    column: usize,
) -> String {
    if category == DiagnosticCategory::Syntax
        && let Some(adapt) = language.profile().adapt_syntax_message
    {
        adapt(source, message, line, column)
    } else {
        message.to_owned()
    }
}

pub(crate) fn localized_message(
    language: Language,
    message: &str,
    locale: crate::localization::UiLanguage,
) -> Option<String> {
    language
        .profile()
        .localized_diagnostic
        .and_then(|localize| localize(message, locale))
}

pub(crate) fn localized_suggestion(language: Language, message: &str) -> Option<&'static str> {
    language
        .profile()
        .diagnostic_suggestion
        .and_then(|suggest| suggest(message))
}

#[cfg(test)]
mod tests {
    use super::{
        AnalysisIdentity, DiagnosticCategory, DiagnosticSeverity, adapt_diagnostic_message,
        analyze, byte_offset_to_char_offset, is_current_analysis, line_column_to_char_offset,
    };
    use crate::languages::model::Language;

    #[test]
    fn converts_utf8_byte_offsets_to_gtk_character_offsets() {
        assert_eq!(byte_offset_to_char_offset("éerro", 2), Some(1));
        assert_eq!(byte_offset_to_char_offset("éerro", 1), None);
    }

    #[test]
    fn converts_line_and_column_after_accented_text() {
        assert_eq!(line_column_to_char_offset("ação\n  ruim", 2, 3), 7);
    }

    #[test]
    fn rejects_results_from_old_document_revisions() {
        let result = AnalysisIdentity {
            generation: 8,
            document_id: 3,
            revision: 12,
            language: Language::GPortugol,
        };
        assert!(!is_current_analysis(result, 9, 3, 12, Language::GPortugol));
        assert!(!is_current_analysis(result, 8, 3, 13, Language::GPortugol));
        assert!(!is_current_analysis(result, 8, 4, 12, Language::GPortugol));
        assert!(is_current_analysis(result, 8, 3, 12, Language::GPortugol));
    }

    #[test]
    fn gportugol_unclosed_block_comment_is_a_nonfatal_warning() {
        let source = "algoritmo teste; início imprima(; /* comentário aberto";
        let diagnostics = analyze(3, "teste.gpt", None, Language::GPortugol, source);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.category == DiagnosticCategory::Syntax)
        );
        let warning = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.category == DiagnosticCategory::StaticAnalysis)
            .expect("the open comment should be reported");

        assert_eq!(warning.severity, DiagnosticSeverity::Warning);
        assert_eq!(warning.document_id, 3);
        assert_eq!(warning.source_name, "teste.gpt");
        assert_eq!(warning.line, 1);
        assert_eq!(warning.column, 35);
        assert_eq!(warning.range.as_ref().map(|range| range.start), Some(34));
    }

    #[test]
    fn missing_potigol_output_argument_marks_its_command_line() {
        let diagnostics = analyze(
            8,
            "teste.poti",
            None,
            Language::Potigol,
            "escreva\nvalor := 1",
        );
        let diagnostic = diagnostics
            .first()
            .expect("the invalid output statement should be reported");

        assert_eq!(diagnostic.category, DiagnosticCategory::Syntax);
        assert_eq!(diagnostic.line, 1);
        assert_eq!(diagnostic.column, 1);
        assert_eq!(diagnostic.offset, 0);
        assert!(diagnostic.range.is_none());
    }

    #[test]
    fn assignment_guidance_respects_potigol_operators_and_ignores_strings_and_comments() {
        let raw = "esperava '=' na declaração de valor";
        let assignment = adapt_diagnostic_message(
            Language::Potigol,
            "jogo.titulo = \"teste\"",
            DiagnosticCategory::Syntax,
            raw,
            1,
            5,
        );
        assert!(assignment.contains("usa ':='"));

        for source in [
            "jogo.titulo := \"teste\"",
            "jogo.titulo == \"teste\"",
            "jogo.titulo >= 1",
            "jogo.titulo \"texto = valor\"",
            "jogo.titulo # comentário =",
        ] {
            assert_eq!(
                adapt_diagnostic_message(
                    Language::Potigol,
                    source,
                    DiagnosticCategory::Syntax,
                    raw,
                    1,
                    5,
                ),
                raw,
                "{source}"
            );
        }
        assert_eq!(
            adapt_diagnostic_message(
                Language::Visualg,
                "jogo.titulo = \"teste\"",
                DiagnosticCategory::Syntax,
                raw,
                1,
                5,
            ),
            raw,
            "only Potigol gets Potigol-specific syntax advice"
        );
    }

    #[test]
    fn lexical_error_after_potigol_output_keeps_its_source_line() {
        let diagnostics = analyze(9, "teste.poti", None, Language::Potigol, "escreva\n@");
        let diagnostic = diagnostics
            .first()
            .expect("the invalid character should be reported");

        assert_eq!(diagnostic.category, DiagnosticCategory::Lexical);
        assert_eq!(diagnostic.line, 2);
    }

    #[test]
    fn lexical_errors_from_all_languages_use_the_common_model() {
        for language in [
            Language::Portugol,
            Language::Visualg,
            Language::GPortugol,
            Language::Potigol,
        ] {
            let diagnostics = analyze(7, "teste", None, language, "@");
            assert!(diagnostics.iter().any(|diagnostic| {
                diagnostic.language == language
                    && diagnostic.severity == DiagnosticSeverity::Error
                    && diagnostic.category == DiagnosticCategory::Lexical
            }));
        }
    }
}

#[cfg(test)]
mod location_tests {
    use super::*;

    #[test]
    fn last_code_lookup_stops_after_cancellation() {
        let checks = std::cell::Cell::new(0);
        let source = "escreva 1\n# comentário\n# fim\n";
        let location = last_code_location(source, Language::Potigol, 3, &|| {
            checks.set(checks.get() + 1);
            checks.get() == 3
        });
        assert_eq!(location, None);
        assert_eq!(checks.get(), 3);
    }

    #[test]
    fn visualg_last_code_location_matches_line_adapter() {
        for source in [
            "  ação // comentário\n\n// fim\n",
            "algoritmo \"aula\"\r\n  inicio\r\n// comentário\r\n",
            "// comentário\r\n\r\n",
            "escreva(\"// literal\")\n   \n",
        ] {
            let count = crate::features::source::SourceIndex::new(source).line_count();
            for line_count in 1..=count {
                let expected = (1..=line_count).rev().find_map(|line| {
                    let code = (Language::Visualg.profile().source_line_code)(source, line);
                    code_column(&code).map(|column| (line, column))
                });
                assert_eq!(
                    last_code_location(source, Language::Visualg, line_count, &|| false),
                    expected
                );
            }
        }
    }

    #[test]
    fn visualg_trailing_lines_measurement() {
        if std::env::var_os("POTOO_MEASURE_LARGE").is_none() {
            return;
        }
        let source = format!(
            "inicio\n  escreva(\"ação\")\n{}",
            "// comentário\n".repeat(500)
        );
        let count = crate::features::source::SourceIndex::new(&source).line_count();
        let start = std::time::Instant::now();
        let expected = (1..=count).rev().find_map(|line| {
            let code = (Language::Visualg.profile().source_line_code)(&source, line);
            code_column(&code).map(|column| (line, column))
        });
        let old = start.elapsed();
        let start = std::time::Instant::now();
        assert_eq!(
            last_code_location(&source, Language::Visualg, count, &|| false),
            expected
        );
        eprintln!(
            "VisuAlg trailing lines: repeated={old:?}, indexed={:?}",
            start.elapsed()
        );
    }
}
