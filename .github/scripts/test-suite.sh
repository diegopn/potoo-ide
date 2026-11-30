#!/bin/sh

set -eu

export PATH="/usr/lib/sdk/rust-stable/bin:$PATH"
# The SDK already sandboxes the tests; avoid a nested image-loader sandbox.
export GLYCIN_DISABLE_SANDBOX=i-know-the-risks
cd "$GITHUB_WORKSPACE"

dbus-run-session -- sh -ec '
  cargo test --locked -- --test-threads=1

  # Each ignored GTK test gets a process with one GTK-owning thread.
  for gtk_test in \
    app::window::component::workspace::tests::settings_changed_before_first_workspace_are_applied \
    app::window::input_cancel_tests::escape_clears_pending_input_and_requests_cancellation \
    ui::components::content_panel::view::debugger_ui_tests::starting_debugging_reveals_controls_before_execution_events \
    ui::components::content_panel::view::editor_diagnostic_presentation_tests::marks_the_exact_multibyte_span_and_clears_old_marks \
    ui::components::content_panel::view::gportugol_syntax_tests::cursor_only_updates_preserve_syntax_and_move_editor_marks \
    ui::components::content_panel::view::gportugol_syntax_tests::gportugol_highlights_keywords_and_comments
  do
    cargo test --locked "$gtk_test" -- --include-ignored --exact --test-threads=1
  done
'
