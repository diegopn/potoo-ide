use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};

pub(crate) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    let errors = match super::analysis_cache::parse(source) {
        Ok(program) => potoo_potigol_interpreter::check(&program)
            .err()
            .unwrap_or_default(),
        Err(errors) => errors,
    };
    errors
        .into_iter()
        .map(|diagnostic| {
            let kind = match diagnostic.kind {
                potoo_potigol_interpreter::DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
                potoo_potigol_interpreter::DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
                potoo_potigol_interpreter::DiagnosticKind::Type => SourceDiagnosticKind::Type,
                potoo_potigol_interpreter::DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
            };
            let (line, column, byte_range) = if let Some((line, column)) =
                missing_output_argument_location(
                    source,
                    kind,
                    &diagnostic.message,
                    diagnostic.span.start.line,
                    diagnostic.span.start.column,
                ) {
                (line, column, None)
            } else {
                (
                    diagnostic.span.start.line,
                    diagnostic.span.start.column,
                    Some(diagnostic.span.start.byte_offset..diagnostic.span.end.byte_offset),
                )
            };
            SourceDiagnostic {
                kind,
                message: diagnostic.message,
                line,
                column,
                byte_range,
            }
        })
        .collect()
}

pub(crate) fn adapt_message(source: &str, message: &str, line: usize, column: usize) -> String {
    if message != "esperava '=' na declaração de valor" {
        return message.to_owned();
    }
    let is_field_assignment = matches!(
        potoo_potigol_interpreter::editor_diagnostic_context(source, message, line, column),
        Some(potoo_potigol_interpreter::EditorDiagnosticContext::FieldAssignment)
    );

    if is_field_assignment {
        "A atribuição em Potigol usa ':='; substitua '=' por ':='.".to_owned()
    } else {
        message.to_owned()
    }
}

pub(crate) fn missing_output_argument_location(
    source: &str,
    kind: SourceDiagnosticKind,
    message: &str,
    diagnostic_line: usize,
    diagnostic_column: usize,
) -> Option<(usize, usize)> {
    if kind != SourceDiagnosticKind::Syntax || message != "esperava uma expressão" {
        return None;
    }
    match potoo_potigol_interpreter::editor_diagnostic_context(
        source,
        message,
        diagnostic_line,
        diagnostic_column,
    )? {
        potoo_potigol_interpreter::EditorDiagnosticContext::MissingOutputArgument {
            line,
            column,
            ..
        } => Some((line, column)),
        potoo_potigol_interpreter::EditorDiagnosticContext::FieldAssignment => None,
    }
}

pub(crate) fn learning_suggestion(
    source: &str,
    line: usize,
    category: crate::features::diagnostics::DiagnosticCategory,
    message: &str,
) -> Option<String> {
    if category != crate::features::diagnostics::DiagnosticCategory::Syntax
        || message != "esperava uma expressão"
    {
        return None;
    }
    let command = source.lines().nth(line.saturating_sub(1))?.trim();
    matches!(command, "escreva" | "imprima")
        .then(|| format!("Informe o valor ou a expressão que será exibida após `{command}`."))
}
