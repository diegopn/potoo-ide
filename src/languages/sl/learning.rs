use crate::languages::model::SourceLineAnalysisOutcome;
use potoo_sl_interpreter as interpreter;

pub(crate) fn profile_adapter(
    source: &str,
    line: usize,
    cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    crate::languages::editor::learning_from_editor(
        source,
        line,
        cancelled,
        super::diagnostics::analyze,
        || {
            let parsed = interpreter::parse_for_editor(source, cancelled)?;
            let program = parsed.program?;
            interpreter::editor_line(&program, source, line)
                .map(|line| crate::languages::editor::map_editor_line!(interpreter, line))
        },
    )
}
