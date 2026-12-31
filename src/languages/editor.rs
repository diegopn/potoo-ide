// Converts interpreter-owned editor facts to the IDE's presentation contract.
macro_rules! map_editor_line {
    ($interpreter:ident, $line:expr) => {{
        use crate::languages::model::{
            SourceCall, SourceConstruct, SourceDimension, SourceLineAnalysis, SourceSymbol,
        };
        let line = $line;
        #[allow(unreachable_patterns)]
        let construct = match line.construct {
            $interpreter::EditorConstruct::Program => SourceConstruct::Program,
            $interpreter::EditorConstruct::Function => SourceConstruct::Function,
            $interpreter::EditorConstruct::Procedure => SourceConstruct::Procedure,
            $interpreter::EditorConstruct::VariableDeclaration => {
                SourceConstruct::VariableDeclaration
            }
            $interpreter::EditorConstruct::Assignment => SourceConstruct::Assignment,
            $interpreter::EditorConstruct::Call => SourceConstruct::Call,
            $interpreter::EditorConstruct::MethodCall => SourceConstruct::MethodCall,
            $interpreter::EditorConstruct::Import => SourceConstruct::Import,
            $interpreter::EditorConstruct::Input => SourceConstruct::Input,
            $interpreter::EditorConstruct::Output => SourceConstruct::Output,
            $interpreter::EditorConstruct::Decision => SourceConstruct::Decision,
            $interpreter::EditorConstruct::Loop => SourceConstruct::Loop,
            $interpreter::EditorConstruct::Return => SourceConstruct::Return,
            $interpreter::EditorConstruct::Unrecognized => SourceConstruct::Unrecognized,
            _ => SourceConstruct::Other,
        };
        let symbol = |symbol: $interpreter::EditorSymbol| SourceSymbol {
            name: symbol.name,
            type_name: symbol.type_name,
            is_constant: symbol.is_constant,
            by_reference: symbol.by_reference,
            dimensions: symbol
                .dimensions
                .into_iter()
                .map(|dimension| SourceDimension {
                    lower_bound: dimension.lower_bound,
                    upper_bound: dimension.upper_bound,
                })
                .collect(),
            initializer: symbol.initializer,
        };
        SourceLineAnalysis {
            line: line.line,
            column: line.column,
            construct,
            name: line.name,
            return_type: line.return_type,
            parameters: line.parameters.into_iter().map(symbol).collect(),
            variables: line.variables.into_iter().map(symbol).collect(),
            call: line.call.map(|call| SourceCall {
                receiver: call.receiver,
                member: call.member,
                arguments: call.arguments,
                library: call.library,
            }),
        }
    }};
}

pub(crate) use map_editor_line;

pub(crate) fn learning_from_editor(
    source: &str,
    line: usize,
    cancelled: &dyn Fn() -> bool,
    diagnostics: fn(&str) -> Vec<crate::languages::model::SourceDiagnostic>,
    inspect: impl FnOnce() -> Option<crate::languages::model::SourceLineAnalysis>,
) -> crate::languages::model::SourceLineAnalysisOutcome {
    use crate::languages::model::{SourceDiagnosticKind, SourceLineAnalysisOutcome};
    if cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let diagnostics = diagnostics(source);
    if cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let analysis = if line == 0
        || diagnostics.iter().any(|diagnostic| {
            diagnostic.line == line && diagnostic.kind != SourceDiagnosticKind::StaticAnalysis
        }) {
        None
    } else {
        inspect()
    };
    if cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    SourceLineAnalysisOutcome::Complete {
        analysis,
        diagnostics,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditorTokenKind {
    Keyword,
    Number,
}

pub(crate) struct EditorLexicalFacts {
    pub(crate) tokens: Vec<(std::ops::Range<usize>, EditorTokenKind)>,
    pub(crate) regions: Vec<(std::ops::Range<usize>, crate::features::source::RegionKind)>,
}

// Native token ranges count characters. Walk them in order to inspect names
// without rescanning the source for each token.
pub(crate) fn native_builtin_matcher<'a>(
    source: &'a str,
    builtins: &'a [&'a str],
) -> impl FnMut(std::ops::Range<usize>) -> bool + 'a {
    let mut boundaries = source
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(source.len()))
        .enumerate()
        .peekable();
    move |range| {
        if builtins.is_empty() {
            return false;
        }
        while boundaries
            .peek()
            .is_some_and(|(index, _)| *index < range.start)
        {
            boundaries.next();
        }
        let Some((_, start)) = boundaries.peek().copied() else {
            return false;
        };
        while boundaries
            .peek()
            .is_some_and(|(index, _)| *index < range.end)
        {
            boundaries.next();
        }
        boundaries
            .peek()
            .and_then(|(_, end)| source.get(start..*end))
            .is_some_and(|word| builtins.contains(&word))
    }
}

// Each interpreter reports character offsets in source order.
macro_rules! native_lexical_facts {
    ($interpreter:ident) => {
        crate::languages::editor::native_lexical_facts!($interpreter, &[])
    };
    ($interpreter:ident, $builtins:expr) => {
        |source: &str, cancelled: &dyn Fn() -> bool| {
            use crate::features::source::RegionKind;
            use crate::languages::editor::{EditorLexicalFacts, EditorTokenKind};
            use $interpreter as native;
            let mut is_builtin =
                crate::languages::editor::native_builtin_matcher(source, $builtins);
            let tokens = native::editor_tokens(source, cancelled)?
                .into_iter()
                .filter_map(|token| {
                    let kind = match token.kind {
                        native::EditorTokenKind::Keyword => EditorTokenKind::Keyword,
                        native::EditorTokenKind::Number => EditorTokenKind::Number,
                        native::EditorTokenKind::Identifier if is_builtin(token.range.clone()) => {
                            EditorTokenKind::Keyword
                        }
                        native::EditorTokenKind::Identifier => return None,
                    };
                    Some((token.range, kind))
                })
                .collect();
            let regions = native::editor_regions(source, cancelled)?
                .into_iter()
                .map(|region| {
                    let kind = match region.kind {
                        native::SourceRegionKind::Literal => RegionKind::Literal,
                        native::SourceRegionKind::Comment => RegionKind::Comment,
                    };
                    (region.range, kind)
                })
                .collect();
            Some(EditorLexicalFacts { tokens, regions })
        }
    };
}

pub(crate) use native_lexical_facts;

#[derive(Clone, Copy, Debug)]
pub(crate) struct EditorConstantCondition {
    pub(crate) value: bool,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct EditorConstantIndex {
    pub(crate) name: String,
    pub(crate) index: i64,
    pub(crate) lower_bound: i64,
    pub(crate) upper_bound: i64,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

macro_rules! native_constant_conditions {
    ($interpreter:ident) => {
        |source: &str| {
            $interpreter::constant_conditions(source)
                .into_iter()
                .map(
                    |condition| crate::languages::editor::EditorConstantCondition {
                        value: condition.value,
                        line: condition.line,
                        column: condition.column,
                    },
                )
                .collect()
        }
    };
}

macro_rules! native_constant_indices {
    ($interpreter:ident) => {
        |source: &str| {
            $interpreter::constant_index_violations(source)
                .into_iter()
                .map(|index| crate::languages::editor::EditorConstantIndex {
                    name: index.name,
                    index: index.index,
                    lower_bound: index.lower_bound,
                    upper_bound: index.upper_bound,
                    line: index.line,
                    column: index.column,
                })
                .collect()
        }
    };
}

pub(crate) use native_constant_conditions;
pub(crate) use native_constant_indices;

#[derive(Clone, Debug)]
pub(crate) struct EditorRegion {
    pub(crate) range: std::ops::Range<usize>,
    pub(crate) kind: crate::features::source::RegionKind,
    pub(crate) closed: bool,
}

macro_rules! native_regions {
    ($interpreter:ident) => {
        |source: &str, cancelled: &dyn Fn() -> bool| {
            use $interpreter as native;
            native::editor_regions(source, cancelled).map(|regions| {
                regions
                    .into_iter()
                    .map(|region| crate::languages::editor::EditorRegion {
                        range: region.range,
                        kind: match region.kind {
                            native::SourceRegionKind::Literal => {
                                crate::features::source::RegionKind::Literal
                            }
                            native::SourceRegionKind::Comment => {
                                crate::features::source::RegionKind::Comment
                            }
                        },
                        closed: region.closed,
                    })
                    .collect()
            })
        }
    };
}

pub(crate) use native_regions;

pub(crate) type RegionAdapter = fn(&str, &dyn Fn() -> bool) -> Option<Vec<EditorRegion>>;

pub(crate) fn masked_source(source: &str, regions: RegionAdapter, mask_literals: bool) -> String {
    use crate::features::source::RegionKind;
    let Some(regions) = regions(source, &|| false) else {
        return source.to_owned();
    };
    let mut characters = source.chars().collect::<Vec<_>>();
    for region in regions {
        if region.kind == RegionKind::Comment || mask_literals {
            let end = region.range.end.min(characters.len());
            let start = region.range.start.min(end);
            for character in &mut characters[start..end] {
                if !matches!(*character, '\r' | '\n') {
                    *character = ' ';
                }
            }
        }
    }
    characters.into_iter().collect()
}

pub(crate) fn source_line(
    source: &str,
    line: usize,
    regions: RegionAdapter,
    endings: crate::features::source::LineEndingPolicy,
) -> String {
    use crate::features::source::{LineEndingPolicy, RegionKind, SourceIndex};
    let index = match endings {
        LineEndingPolicy::Universal => SourceIndex::new(source),
        LineEndingPolicy::LfOnly => SourceIndex::new_lf_only(source),
    };
    let Some(range) = index.line_range(line) else {
        return String::new();
    };
    let text = &source[range.clone()];
    let Some(regions) = regions(source, &|| false) else {
        return text.to_owned();
    };
    let start = source[..range.start].chars().count();
    let end = start + text.chars().count();
    let mut characters = None;
    for region in regions {
        if region.kind != RegionKind::Comment
            || region.range.end <= start
            || region.range.start >= end
        {
            continue;
        }
        let characters = characters.get_or_insert_with(|| text.chars().collect::<Vec<_>>());
        let first = region.range.start.saturating_sub(start);
        let last = region.range.end.min(end) - start;
        for character in &mut characters[first..last] {
            if !matches!(*character, '\r' | '\n') {
                *character = ' ';
            }
        }
    }
    characters.map_or_else(
        || text.to_owned(),
        |characters| characters.into_iter().collect(),
    )
}

macro_rules! native_source_line {
    ($interpreter:ident, $endings:ident) => {
        |source: &str, line: usize| {
            crate::languages::editor::source_line(
                source,
                line,
                crate::languages::editor::native_regions!($interpreter),
                crate::features::source::LineEndingPolicy::$endings,
            )
        }
    };
}

macro_rules! native_blank_line {
    ($interpreter:ident, $endings:ident) => {
        |source: &str, line: usize| {
            (crate::languages::editor::native_source_line!($interpreter, $endings))(source, line)
                .trim()
                .is_empty()
        }
    };
}

#[cfg(test)]
macro_rules! native_masked_source {
    ($interpreter:ident) => {
        |source: &str| {
            crate::languages::editor::masked_source(
                source,
                crate::languages::editor::native_regions!($interpreter),
                true,
            )
        }
    };
}

pub(crate) use native_blank_line;
#[cfg(test)]
pub(crate) use native_masked_source;
pub(crate) use native_source_line;

#[cfg(test)]
mod tests {
    use crate::features::source::RegionKind;
    use crate::languages::model::Language;

    #[test]
    fn selected_line_matches_masking_the_complete_source() {
        use crate::features::source::{LineEndingPolicy, SourceIndex};

        for language in Language::ALL {
            let profile = language.profile();
            for source in [
                language.sample(),
                "é🙂 // comentário\r\n/* α\nβ */ valor\rfinal\n# nota",
                "\"texto // literal\"\n/* comentário sem fim",
                "",
            ] {
                let masked = super::masked_source(source, profile.editor_regions, false);
                let index = match profile.line_endings {
                    LineEndingPolicy::Universal => SourceIndex::new(&masked),
                    LineEndingPolicy::LfOnly => SourceIndex::new_lf_only(&masked),
                };
                for line in 0..=index.line_count() + 1 {
                    let code = (profile.source_line_code)(source, line);
                    assert_eq!(
                        code,
                        index.line_text(line).unwrap_or_default(),
                        "{language:?}, line {line}"
                    );
                    if (profile.is_blank_or_line_comment)(source, line) {
                        assert!(code.trim().is_empty(), "{language:?}, line {line}");
                    }
                }
            }
        }
    }

    #[test]
    fn native_source_regions_preserve_language_rules_and_unicode_positions() {
        for (language, source, comment) in [
            (Language::Portugol, "ação // nota", "// nota"),
            (Language::GPortugol, "ação // nota", "// nota"),
            (Language::Visualg, "ação // nota", "// nota"),
            (Language::Mapler, "ação // nota", "// nota"),
            (Language::Calango, "ação // nota", "// nota"),
            (Language::Potigol, "ação # nota\n", "# nota"),
        ] {
            let regions = (language.profile().editor_regions)(source, &|| false).unwrap();
            let region = regions
                .iter()
                .find(|region| region.kind == RegionKind::Comment)
                .unwrap_or_else(|| panic!("{language:?}: {regions:?}"));
            let text: String = source
                .chars()
                .skip(region.range.start)
                .take(region.range.len())
                .collect();
            assert_eq!(text.trim_end(), comment, "{language:?}");
            assert_eq!(region.range.start, 5, "{language:?}");
            assert!((language.profile().editor_regions)(source, &|| true).is_none());
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct EditorExpression {
    pub(crate) text: Option<String>,
    pub(crate) target: Option<String>,
    pub(crate) integer_range: Option<std::ops::Range<usize>>,
}

macro_rules! native_expression {
    ($interpreter:ident) => {
        |source: &str, line: usize, column: usize| {
            $interpreter::editor_expression(source, line, column).map(|expression| {
                crate::languages::editor::EditorExpression {
                    text: expression.text,
                    target: expression.target,
                    integer_range: expression.integer_range,
                }
            })
        }
    };
}

pub(crate) use native_expression;
