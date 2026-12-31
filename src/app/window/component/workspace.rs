use super::super::*;
use super::MainUi;

pub(in crate::app::window) struct WorkspaceUi {
    pub(super) root: gtk::Widget,
    pub(super) editor_tabs: gtk::Box,
    pub(super) code_buffer: gtk::TextBuffer,
    pub(super) code_view: sourceview5::View,
    pub(super) completion_provider: content_panel::CompletionProvider,
    pub(super) syntax_tags: SyntaxTags,
    pub(super) syntax_revision: content_panel::SyntaxRevisionKey,
    pub(super) syntax_buffer_revision: u64,
    pub(super) buffer_revision: Rc<Cell<u64>>,
    pub(super) suppress_source_changes: Rc<Cell<bool>>,
    pub(super) highlight_queue: content_panel::HighlightQueue,
    pub(super) output_buffer: gtk::TextBuffer,
    pub(super) output_view: gtk::TextView,
    pub(super) problems_tab: gtk::Button,
    pub(super) problems_list: gtk::Box,
    pub(super) input_entry: gtk::Entry,
    pub(super) input_row: gtk::Box,
    pub(super) input_submit: gtk::Button,
    pub(super) output_status: gtk::Label,
    pub(super) debugger_start: gtk::Button,
    pub(super) debugger_controls: gtk::Stack,
    pub(super) debugger_step: gtk::Button,
    pub(super) debugger_continue: gtk::Button,
    pub(super) debugger_stop: gtk::Button,
    pub(super) debugger_position: gtk::Label,
    pub(super) debugger_variables: gtk::TextBuffer,
    pub(super) debugger_learning: content_panel::DebuggerLearningUi,
    pub(super) tools_panel: gtk::Box,
    pub(super) right_panel_revealer: gtk::Revealer,
    pub(super) right_panel_stack: gtk::Stack,
    pub(super) learning_tool_button: gtk::Button,
    pub(super) debugger_tool_button: gtk::Button,
    pub(super) game_preview_button: gtk::Button,
    pub(super) game_preview_stack: gtk::Stack,
    pub(super) game_preview_area: gtk::DrawingArea,
    pub(super) game_preview_open_button: gtk::Button,
    pub(super) robot_simulator_button: gtk::Button,
    pub(super) robot_drawing_area: gtk::DrawingArea,
    pub(super) robot_world: Rc<Cell<crate::features::robot::RobotWorld>>,
    pub(super) robot_position_label: gtk::Label,
    pub(super) robot_reset_button: gtk::Button,
    pub(super) robot_configure_button: gtk::Button,
    pub(super) learning_spinner: gtk::Spinner,
    pub(super) learning_analysis_stack: gtk::Stack,
    pub(super) learning_line_title: gtk::Label,
    pub(super) learning_explanation: gtk::Label,
    pub(super) learning_experiment: gtk::Label,
    pub(super) learning_concept_section: gtk::Box,
    pub(super) learning_experiment_section: gtk::Box,
    pub(super) learning_concept_title: gtk::Label,
    pub(super) learning_concept_text: gtk::Label,
    pub(super) learning_problem_list: gtk::Box,
    pub(super) learning_problem_empty: gtk::Label,
}

pub(super) fn should_initialize_workspace(
    start_page_visible: bool,
    workspace_exists: bool,
) -> bool {
    !start_page_visible && !workspace_exists
}

fn initial_editor_source(contents: Option<&str>) -> &str {
    contents.unwrap_or_else(|| Language::Portugol.sample())
}

fn cursor_line_for_mark(buffer: &gtk::TextBuffer, mark: &gtk::TextMark) -> Option<usize> {
    (mark == &buffer.get_insert())
        .then(|| (buffer.iter_at_offset(buffer.cursor_position()).line() + 1) as usize)
}

fn build_program_input(ui_language: UiLanguage) -> gtk::Entry {
    let input_entry = gtk::Entry::new();
    input_entry.set_hexpand(true);
    input_entry.add_css_class("potoo-program-input");
    input_entry.set_placeholder_text(Some(tr(ui_language, "Digite um valor e pressione Enter")));
    input_entry.set_tooltip_text(Some(tr(
        ui_language,
        "Pressione Esc para cancelar a execução.",
    )));
    input_entry
}

fn apply_editor_preferences(
    code_view: &sourceview5::View,
    font_size: u32,
    line_numbers_visible: bool,
    word_wrap: bool,
    indent_width: u32,
) {
    code_view.set_show_line_numbers(line_numbers_visible);
    code_view.set_wrap_mode(if word_wrap {
        gtk::WrapMode::WordChar
    } else {
        gtk::WrapMode::None
    });
    code_view.set_indent_width(indent_width as i32);
    code_view.set_tab_width(indent_width);
    code_view.add_css_class(&format!("potoo-font-{font_size}"));
}

pub(super) fn build_workspace_ui(
    model: &MainWindow,
    ui: &MainUi,
    sender: ComponentSender<MainWindow>,
) -> WorkspaceUi {
    let ui_language = model.ui_language;
    let active_document = model.active_document();
    let initial_language = active_document
        .map(|document| document.language)
        .unwrap_or(Language::Portugol);
    let source_buffer = sourceview5::Buffer::new(None::<&gtk::TextTagTable>);
    let code_buffer = source_buffer.clone().upcast::<gtk::TextBuffer>();
    code_buffer.set_text(initial_editor_source(
        active_document.map(|document| document.contents.as_str()),
    ));
    let syntax_tags = content_panel::make_syntax_tags(&code_buffer);
    content_panel::set_syntax_palette(&syntax_tags, model.dark);
    let highlight_queue = content_panel::HighlightQueue::default();
    highlight_queue.start(&code_buffer, initial_language, &syntax_tags);
    let syntax_revision = content_panel::SyntaxRevisionKey::new(
        active_document.map(|document| document.id),
        active_document.map(|document| document.revision),
        initial_language,
    );
    let buffer_revision = Rc::new(Cell::new(0_u64));
    let suppress_source_changes = Rc::new(Cell::new(false));

    let code_view = sourceview5::View::with_buffer(&source_buffer);
    code_view.set_direction(gtk::TextDirection::Ltr);
    apply_editor_preferences(
        &code_view,
        model.font_size,
        model.line_numbers_visible,
        model.word_wrap,
        model.indent_width,
    );
    sourceview5::prelude::ViewExt::gutter(&code_view, gtk::TextWindowType::Left)
        .add_css_class("potoo-code-gutter");
    content_panel::install_diagnostic_markers(&code_view, model.dark);
    code_view.set_monospace(true);
    code_view.set_left_margin(12);
    code_view.set_right_margin(16);
    code_view.set_top_margin(14);
    code_view.set_bottom_margin(14);
    code_view.set_auto_indent(true);
    code_view.set_insert_spaces_instead_of_tabs(true);
    code_view.set_indent_on_tab(true);
    code_view.add_css_class("potoo-code-editor");
    let completion_provider = content_panel::CompletionProvider::new();
    completion_provider.set_ui_language(ui_language);
    completion_provider.set_language(
        active_document
            .map(|document| document.language)
            .filter(|language| crate::languages::completion::is_available(*language)),
    );
    let completion = code_view.completion();
    completion.set_page_size(8);
    completion.set_select_on_show(true);
    completion.set_show_icons(false);
    completion.set_remember_info_visibility(false);
    completion.add_provider(&completion_provider);

    let code_scroll = gtk::ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&code_view)
        .build();

    let editor_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    editor_row.add_css_class("potoo-editor-row");
    editor_row.append(&code_scroll);

    let editor_tabs = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    editor_tabs.set_hexpand(true);
    let save_tooltip = tr(
        ui_language,
        if cfg!(target_os = "macos") {
            "Salvar arquivo (⌘S)"
        } else {
            "Salvar arquivo (Ctrl+S)"
        },
    );
    let save_button = gtk::Button::new();
    let save_content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    save_content.append(&icon("save"));
    save_content.append(&gtk::Label::new(Some(tr(ui_language, "Salvar"))));
    save_button.set_child(Some(&save_content));
    save_button.set_tooltip_text(Some(save_tooltip));
    save_button.add_css_class("potoo-save-button");

    let editor_actions = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    editor_actions.add_css_class("potoo-editor-tab-actions");
    editor_actions.append(&save_button);
    let tab_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    tab_bar.add_css_class("potoo-editor-tabbar");
    tab_bar.append(&editor_tabs);
    tab_bar.append(&editor_actions);

    let editor = gtk::Box::new(gtk::Orientation::Vertical, 0);
    editor.add_css_class("potoo-editor");
    editor.append(&tab_bar);
    editor.append(&editor_row);

    let output_ui: content_panel::OutputPanelUi =
        content_panel::build_output_panel(ui_language, sender.clone());
    let output_panel = output_ui.panel;
    let debugger_page = output_ui.debugger_page;
    let output_buffer = output_ui.output_buffer;
    let output_tab_output = output_ui.output_tab;
    let problems_tab = output_ui.problems_tab;
    let output_view = output_ui.output_view;
    let problems_list = output_ui.problems_list;
    let debugger_controls = output_ui.debugger_controls;
    let debugger_start = output_ui.debugger_start;
    let debugger_step = output_ui.debugger_step;
    let debugger_continue = output_ui.debugger_continue;
    let debugger_stop = output_ui.debugger_stop;
    let debugger_position = output_ui.debugger_position;
    let debugger_variables = output_ui.debugger_variables;
    let debugger_learning = output_ui.debugger_learning;
    let input_entry = build_program_input(ui_language);
    let input_submit = gtk::Button::with_label(tr(ui_language, "Enviar"));
    input_submit.add_css_class("potoo-program-input-submit");
    let input_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    input_row.set_margin_start(12);
    input_row.set_margin_end(12);
    input_row.set_margin_top(6);
    input_row.set_margin_bottom(6);
    input_row.append(&input_entry);
    input_row.append(&input_submit);
    input_row.set_visible(false);
    let output_status = gtk::Label::new(Some(tr(ui_language, "Pronto para executar")));
    output_status.set_xalign(0.0);
    output_status.add_css_class("potoo-muted");
    let output_status_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    output_status_row.add_css_class("potoo-output-status-row");
    let output_ready_icon = icon("ready");
    output_ready_icon.set_margin_start(12);
    output_status.set_margin_end(12);
    output_status_row.append(&output_ready_icon);
    output_status_row.append(&output_status);

    let output_area = gtk::Box::new(gtk::Orientation::Vertical, 0);
    output_area.add_css_class("potoo-output-area");
    output_area.append(&output_panel);
    output_area.append(&input_row);
    output_area.append(&output_status_row);

    let editor_output = gtk::Paned::new(gtk::Orientation::Vertical);
    editor_output.set_wide_handle(false);
    editor_output.set_start_child(Some(&editor));
    editor_output.set_end_child(Some(&output_area));
    editor_output.set_resize_start_child(true);
    editor_output.set_resize_end_child(false);
    editor_output.set_shrink_start_child(true);
    editor_output.set_shrink_end_child(false);
    editor_output.set_position(570);
    let window_for_output = ui.window.downgrade();
    let attempts = Cell::new(0);
    editor_output.add_tick_callback(move |paned, _| {
        let Some(window) = window_for_output.upgrade() else {
            return gtk::glib::ControlFlow::Break;
        };
        attempts.set(attempts.get() + 1);
        let height = paned.height();
        let window_height = window.height();
        if attempts.get() < 64
            && (height <= 0 || window_height <= 0 || height < window_height.saturating_sub(150))
        {
            return gtk::glib::ControlFlow::Continue;
        }
        if height > 0 {
            paned.set_position(height.saturating_sub(218).max(0));
        }
        gtk::glib::ControlFlow::Break
    });

    let learning_ui = content_panel::build_learning_panel(ui_language);
    let tools_ui = content_panel::build_tool_panel(
        learning_ui.panel.clone(),
        debugger_page,
        ui_language,
        sender.clone(),
    );
    let tools_panel = tools_ui.panel.clone();
    let editor_and_tools = gtk::Paned::new(gtk::Orientation::Horizontal);
    editor_and_tools.set_wide_handle(false);
    editor_and_tools.set_start_child(Some(&editor_output));
    editor_and_tools.set_end_child(Some(&tools_panel));
    editor_and_tools.set_resize_start_child(true);
    editor_and_tools.set_resize_end_child(false);
    editor_and_tools.set_shrink_start_child(false);
    editor_and_tools.set_shrink_end_child(false);
    editor_and_tools.set_position(820);
    let attempts = Cell::new(0);
    editor_and_tools.add_tick_callback(move |paned, _| {
        let width = paned.width();
        attempts.set(attempts.get() + 1);
        if width <= 0 && attempts.get() < 64 {
            return gtk::glib::ControlFlow::Continue;
        }
        if width > 0 {
            paned.set_position(width.saturating_sub(348).max(440));
        }
        gtk::glib::ControlFlow::Break
    });
    let paned_for_tools = editor_and_tools.clone();
    tools_ui
        .revealer
        .connect_child_revealed_notify(move |revealer| {
            let width = paned_for_tools.width();
            if width > 0 {
                let panel_width = if revealer.is_child_revealed() {
                    348
                } else {
                    42
                };
                paned_for_tools.set_position(width.saturating_sub(panel_width).max(440));
            }
        });

    let workspace = gtk::Paned::new(gtk::Orientation::Horizontal);
    workspace.set_wide_handle(false);
    workspace.set_start_child(Some(&ui.sidebar_widget));
    workspace.set_end_child(Some(&editor_and_tools));
    workspace.set_resize_start_child(false);
    workspace.set_resize_end_child(true);
    workspace.set_shrink_start_child(false);
    workspace.set_shrink_end_child(false);
    workspace.set_position(242);
    workspace.set_vexpand(true);

    let sender_for_save = sender.clone();
    save_button.connect_clicked(move |_| {
        sender_for_save.input(MainWindowMsg::SaveCurrent);
    });

    let sender_for_run = sender.clone();
    let output_tab_for_run = output_tab_output.clone();
    ui.run_button.connect_clicked(move |_| {
        output_tab_for_run.emit_clicked();
        sender_for_run.input(MainWindowMsg::Run);
    });

    let sender_for_program_input = sender.clone();
    input_entry.connect_activate(move |entry| {
        sender_for_program_input.input(MainWindowMsg::SubmitProgramInput(entry.text().to_string()));
        entry.set_text("");
    });
    let entry_for_submit = input_entry.clone();
    input_submit.connect_clicked(move |_| entry_for_submit.emit_activate());

    let sender_for_character_input = sender.clone();
    input_entry.connect_changed(move |entry| {
        sender_for_character_input
            .input(MainWindowMsg::ProgramInputChanged(entry.text().to_string()));
    });

    let sender_for_input_cancel = sender.clone();
    input_entry.add_controller(super::super::view::input_cancel_controller(
        &input_entry,
        move || {
            sender_for_input_cancel.input(MainWindowMsg::StopDebug);
        },
    ));

    let pending_syntax_edit = Rc::new(Cell::new(None));
    let pending_edit_for_insert = pending_syntax_edit.clone();
    let pending_source_edit = Rc::new(Cell::new(None));
    let pending_source_for_insert = pending_source_edit.clone();
    let insert_tags = syntax_tags.clone();
    code_buffer.connect_insert_text(move |_, iter, text| {
        pending_source_for_insert.set(Some(content_panel::SourceEdit::insertion(
            iter.offset(),
            text,
        )));
        pending_edit_for_insert.set(Some(content_panel::SyntaxEdit::insertion(
            iter,
            text,
            &insert_tags,
        )));
    });

    let pending_edit_for_delete = pending_syntax_edit.clone();
    let pending_source_for_delete = pending_source_edit.clone();
    let delete_tags = syntax_tags.clone();
    code_buffer.connect_delete_range(move |buffer, start, end| {
        pending_source_for_delete.set(Some(content_panel::SourceEdit::deletion(
            start.offset(),
            end.offset(),
        )));
        pending_edit_for_delete.set(Some(content_panel::SyntaxEdit::deletion(
            buffer,
            start,
            end,
            &delete_tags,
        )));
    });

    let sender_for_source = sender.clone();
    let pending_edit_for_source = pending_syntax_edit;
    let pending_source_for_change = pending_source_edit;
    let buffer_revision_for_source = buffer_revision.clone();
    let highlight_queue_for_source = highlight_queue.clone();
    let suppress_source_for_change = suppress_source_changes.clone();
    code_buffer.connect_changed(move |buffer| {
        if suppress_source_for_change.get() {
            pending_source_for_change.take();
            pending_edit_for_source.take();
            return;
        }
        highlight_queue_for_source.invalidate();
        let source_edit = pending_source_for_change.take().unwrap_or_else(|| {
            content_panel::SourceEdit::snapshot(
                buffer
                    .text(&buffer.start_iter(), &buffer.end_iter(), true)
                    .to_string(),
            )
        });
        let revision = buffer_revision_for_source.get().wrapping_add(1);
        buffer_revision_for_source.set(revision);
        sender_for_source.input(MainWindowMsg::SourceChanged(
            source_edit,
            pending_edit_for_source.take(),
            revision,
        ));
    });

    let sender_for_cursor = sender;
    code_buffer.connect_mark_set(move |buffer, _, mark| {
        if let Some(line) = cursor_line_for_mark(buffer, mark) {
            sender_for_cursor.input(MainWindowMsg::CursorMoved(line));
        }
    });

    WorkspaceUi {
        root: workspace.upcast::<gtk::Widget>(),
        editor_tabs,
        code_buffer,
        code_view,
        completion_provider,
        syntax_tags,
        syntax_revision,
        syntax_buffer_revision: buffer_revision.get(),
        buffer_revision,
        suppress_source_changes,
        highlight_queue,
        output_buffer,
        output_view,
        problems_tab,
        problems_list,
        input_entry,
        input_row,
        input_submit,
        output_status,
        debugger_start,
        debugger_controls,
        debugger_step,
        debugger_continue,
        debugger_stop,
        debugger_position,
        debugger_variables,
        debugger_learning,
        tools_panel,
        right_panel_revealer: tools_ui.revealer,
        right_panel_stack: tools_ui.stack,
        learning_tool_button: tools_ui.learning_button,
        debugger_tool_button: tools_ui.debugger_button,
        game_preview_button: tools_ui.game_preview_button,
        game_preview_stack: tools_ui.game_preview_stack,
        game_preview_area: tools_ui.game_preview_area,
        game_preview_open_button: tools_ui.game_preview_open_button,
        robot_simulator_button: tools_ui.robot_simulator_button,
        robot_drawing_area: tools_ui.robot_drawing_area,
        robot_world: tools_ui.robot_world,
        robot_position_label: tools_ui.robot_position_label,
        robot_reset_button: tools_ui.robot_reset_button,
        robot_configure_button: tools_ui.robot_configure_button,
        learning_spinner: learning_ui.spinner,
        learning_analysis_stack: learning_ui.analysis_stack,
        learning_line_title: learning_ui.line_title,
        learning_explanation: learning_ui.explanation,
        learning_experiment: learning_ui.experiment,
        learning_concept_section: learning_ui.concept_section,
        learning_experiment_section: learning_ui.experiment_section,
        learning_concept_title: learning_ui.concept_title,
        learning_concept_text: learning_ui.concept_text,
        learning_problem_list: learning_ui.problem_list,
        learning_problem_empty: learning_ui.problem_empty,
    }
}

pub(super) fn initialize_workspace_if_needed(
    model: &MainWindow,
    ui: &mut MainUi,
    sender: ComponentSender<MainWindow>,
) {
    if !should_initialize_workspace(model.start_page_visible, ui.workspace.is_some()) {
        return;
    }

    let workspace = build_workspace_ui(model, ui, sender);
    model
        .graphics_host
        .set_jerimum_preview_area(workspace.game_preview_area.clone());
    ui.workspace_host.append(&workspace.root);
    ui.workspace = Some(workspace);
    ui.displayed_active_document_id = model.active_document_id;
}

#[cfg(test)]
mod tests {
    use super::{
        apply_editor_preferences, build_program_input, cursor_line_for_mark, initial_editor_source,
        should_initialize_workspace,
    };
    use crate::app::window::localization::UiLanguage;
    use crate::languages::model::Language;
    use gtk::prelude::*;

    #[test]
    #[ignore = "requires a GTK display; run with Xvfb"]
    fn cursor_notifications_ignore_selection_and_other_marks() {
        gtk::init().expect("GTK should initialize under a display");
        let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
        buffer.set_text("first\nsecond");
        let selection = buffer.selection_bound();
        let other = buffer.create_mark(None, &buffer.start_iter(), true);
        assert_eq!(cursor_line_for_mark(&buffer, &selection), None);
        assert_eq!(cursor_line_for_mark(&buffer, &other), None);
        buffer.place_cursor(&buffer.end_iter());
        assert_eq!(cursor_line_for_mark(&buffer, &buffer.get_insert()), Some(2));
    }

    #[test]
    fn workspace_creation_policy_defers_fresh_start() {
        assert!(!should_initialize_workspace(true, false));
        assert!(should_initialize_workspace(false, false));
    }

    #[test]
    fn workspace_creation_policy_builds_once_when_requested() {
        assert!(!should_initialize_workspace(false, true));
        assert!(!should_initialize_workspace(true, true));
    }

    #[test]
    fn empty_project_keeps_default_sample() {
        assert_eq!(initial_editor_source(None), Language::Portugol.sample());
    }

    #[test]
    fn opened_file_content_is_shown() {
        let source = "algoritmo\n  escreva(\"Olá\")\nfimalgoritmo";

        assert_eq!(initial_editor_source(Some(source)), source);
    }

    #[test]
    #[ignore = "requires a GTK display; run with xvfb-run"]
    fn program_input_expands_to_the_output_panel_width() {
        gtk::init().expect("GTK should initialize under a display");
        let window = gtk::Window::new();
        window.set_default_size(640, 320);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let input = build_program_input(UiLanguage::Portuguese);
        input.set_visible(true);
        container.append(&input);
        window.set_child(Some(&container));
        window.present();

        let main_context = gtk::glib::MainContext::default();
        for _ in 0..20 {
            while main_context.pending() {
                main_context.iteration(false);
            }
        }

        assert!(
            input.width() >= 500,
            "the program input should expand across a 640px output panel; got {}px",
            input.width()
        );
        window.close();
    }

    #[test]
    fn unclean_session_is_restored_on_first_workspace_render() {
        use crate::app::window::persistence::{SessionDocument, SessionSnapshot, restore_session};

        let source = "algoritmo recuperado\n  escreva(\"rascunho\")\nfimalgoritmo";
        let (documents, active_document_id, recovered_changes) = restore_session(SessionSnapshot {
            clean_exit: false,
            project_root: None,
            active_index: 0,
            documents: vec![SessionDocument {
                path: None,
                name: "recuperado.por".to_owned(),
                language: Language::Portugol,
                contents: source.to_owned(),
                saved_contents: "versão salva".to_owned(),
            }],
        });
        let active_document = documents
            .iter()
            .find(|document| Some(document.id) == active_document_id)
            .expect("the restored active document should exist");

        assert!(recovered_changes);
        assert_eq!(
            initial_editor_source(Some(&active_document.contents)),
            source
        );
    }

    #[test]
    #[ignore = "requires a GTK display; run with xvfb-run"]
    fn settings_changed_before_first_workspace_are_applied() {
        use gtk::prelude::*;

        gtk::init().expect("GTK should initialize under Xvfb");
        let buffer = sourceview5::Buffer::new(None::<&gtk::TextTagTable>);
        let view = sourceview5::View::with_buffer(&buffer);
        apply_editor_preferences(&view, 18, false, true, 2);

        assert_eq!(view.property::<i32>("indent-width"), 2);
        assert_eq!(view.property::<u32>("tab-width"), 2);
        assert!(!view.property::<bool>("show-line-numbers"));
        assert_eq!(view.wrap_mode(), gtk::WrapMode::WordChar);
        assert!(view.has_css_class("potoo-font-18"));
    }
}
