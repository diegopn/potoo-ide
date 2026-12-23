use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceDiagnosticKind {
    Lexical,
    Syntax,
    Type,
    Runtime,
    StaticAnalysis,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceDiagnostic {
    pub(crate) kind: SourceDiagnosticKind,
    pub(crate) message: String,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) byte_range: Option<Range<usize>>,
}

impl SourceDiagnostic {
    pub(crate) fn at_line(
        kind: SourceDiagnosticKind,
        message: String,
        line: usize,
        column: usize,
    ) -> Self {
        Self {
            kind,
            message,
            line,
            column,
            byte_range: None,
        }
    }
}
