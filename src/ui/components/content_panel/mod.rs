mod completion;
mod model;
mod view;

pub(crate) use completion::Provider as CompletionProvider;
pub(crate) use model::SourceDocument;
pub(crate) use view::{
    CursorHighlights, DebuggerLearningUi, OutputPanelUi, SyntaxRevisionKey, SyntaxTags,
    apply_diagnostics, build_learning_panel, build_output_panel, build_tool_panel,
    highlight_buffer, install_diagnostic_markers, make_syntax_tags, rebuild_editor_tabs,
    set_syntax_palette, should_rehighlight, show_diagnostics, show_learning_problems,
    update_cursor_highlights,
};
