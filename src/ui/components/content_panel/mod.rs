mod completion;
mod model;
mod view;

pub(crate) use completion::Provider as CompletionProvider;
pub(crate) use model::{SourceDocument, SourceEdit};
pub(crate) use view::{
    CursorHighlights, DebuggerLearningUi, OutputPanelUi, SyntaxEdit, SyntaxRevisionKey, SyntaxTags,
    apply_diagnostics, build_learning_panel, build_output_panel, build_tool_panel,
    highlight_buffer, highlight_buffer_incrementally, install_diagnostic_markers, make_syntax_tags,
    rebase_cursor_highlights, rebuild_editor_tabs, robot_position_text, set_syntax_palette,
    should_rehighlight, show_diagnostics, show_learning_problems, update_cursor_highlights,
};
