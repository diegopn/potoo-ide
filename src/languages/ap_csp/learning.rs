use crate::languages::model::SourceLineAnalysisOutcome;
use potoo_ap_csp_pseudocode_interpreter as interpreter;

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
            interpreter::editor_analysis(source, line, cancelled)
                .map(|line| crate::languages::editor::map_editor_line!(interpreter, line))
        },
    )
}
