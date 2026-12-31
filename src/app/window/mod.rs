mod analysis;
mod component;
mod dialogs;
mod documents;
mod execution_events;
mod learning;
mod localization;
mod messages;
mod output_buffer;
mod persistence;
mod project;
mod project_files;
mod settings;
#[cfg(test)]
mod tests;
mod view;

#[cfg(test)]
use self::analysis::{
    CurrentLearningAnalysis, LearningAnalysisIdentity, invalidate_learning_hint,
    merge_editor_diagnostics,
};
use self::analysis::{
    DiagnosticNavigation, DiagnosticsAnalysisWorker, LearningAnalysisWorker,
    project_scan_is_current,
};
use self::dialogs::*;
use self::learning::*;
use self::localization::{ThemePreference, theme_is_dark};
#[cfg(test)]
use self::localization::{UI_TRANSLATION_KEYS, translate_known_text};
pub(crate) use self::localization::{UiLanguage, tr};
pub(crate) use self::messages::{MainWindowMsg, RightPanelSection, should_persist_after};
use self::persistence::*;
use self::project::*;
#[cfg(test)]
use self::view::input_cancel_controller;

use crate::features::diagnostics::{self, AnalysisIdentity, EditorDiagnostic};
use crate::features::execution::{
    self, ControlAction, DebuggerSnapshot, ExecutionEvent, InputPrompt,
};
use crate::features::learning::{LearningHint, LearningTopic, learning_hint_with_adapter};
use crate::features::robot::RobotWorld;
use crate::languages::model::{Language, ProjectTemplate};
use crate::ui::{
    components::{
        content_panel::{self, SourceDocument, SyntaxTags},
        header, sidebar,
        sidebar::ProjectFile,
        start_page,
    },
    helpers::icon,
};
use gtk::prelude::*;
use relm4::prelude::*;
use sourceview5::prelude::*;
use std::io::{self, Write};
use std::{
    cell::{Cell, RefCell},
    fs,
    fs::OpenOptions,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::Sender,
    },
    time::Duration,
};

const MAX_EXECUTION_EVENTS_PER_TICK: usize = 128;
pub(crate) struct MainWindow {
    window: gtk::ApplicationWindow,
    audio_host: crate::features::media::audio::AudioHost,
    graphics_host: crate::features::media::graphics::GraphicsHost,
    new_file_language: Language,
    documents: Vec<SourceDocument>,
    active_document_id: Option<u64>,
    next_document_id: u64,
    project_root: Option<PathBuf>,
    project_name: String,
    project_files: Arc<[ProjectFile]>,
    project_generation: u64,
    project_scan_generation: u64,
    project_scan_worker: project_files::ProjectScanWorker,
    source_buffer_revision: u64,
    last_syntax_edit: Cell<Option<content_panel::SyntaxEdit>>,
    pending_project: Option<PathBuf>,
    pending_project_scan: Option<(PathBuf, Vec<ProjectFile>)>,
    approved_project_switch: Option<PathBuf>,
    project_load_pending: bool,
    project_refresh_needed: bool,
    pending_close_document_id: Option<u64>,
    pending_close_after_save_id: Option<u64>,
    pending_save_as_id: Option<u64>,
    pending_ui_language: Option<UiLanguage>,
    pending_language_save_as_id: Option<u64>,
    reopen_settings_after_language_restart: bool,
    pending_close_app: bool,
    close_app_ready: bool,
    ui_language: UiLanguage,
    preferred_ui_language: UiLanguage,
    theme: ThemePreference,
    dark: bool,
    font_size: u32,
    line_numbers_visible: bool,
    word_wrap: bool,
    indent_width: u32,
    recovery_generation: u64,
    recovery_debounce: analysis::DebounceTimer,
    session_writer: SessionWriter,
    settings_visible: bool,
    output_text: String,
    output_revision: u64,
    output_status: String,
    problem_text: String,
    debugger_error: bool,
    game_preview_active: bool,
    robot_world: RobotWorld,
    next_execution_id: u64,
    active_execution_id: Option<u64>,
    debugging_active: bool,
    execution_document_id: Option<u64>,
    execution_line: Option<usize>,
    execution_project_root: Option<PathBuf>,
    debugger_document_id: Option<u64>,
    execution_input: Option<Sender<String>>,
    execution_control: Option<Sender<ControlAction>>,
    execution_cancellable: Option<gtk::gio::Cancellable>,
    file_selection_cancellable: Option<(u64, gtk::gio::Cancellable)>,
    input_requested: bool,
    input_prompt: Option<InputPrompt>,
    debugger_snapshot: Option<Arc<DebuggerSnapshot>>,
    debugger_learning_hint: Option<LearningHint>,
    execution_diagnostics: Arc<[execution::ExecutionDiagnostic]>,
    execution_diagnostics_document_id: Option<u64>,
    execution_source_fingerprint: Option<u64>,
    diagnostics_generation: u64,
    diagnostics_worker: DiagnosticsAnalysisWorker,
    diagnostics_debounce: analysis::DebounceTimer,
    diagnostics_active_document_id: Option<u64>,
    diagnostics_pending: Option<AnalysisIdentity>,
    navigation_serial: u64,
    navigation_target: Option<DiagnosticNavigation>,
    learning_generation: u64,
    learning_revision: u64,
    learning_cursor_line: usize,
    learning_document_id: Option<u64>,
    learning_language: Option<Language>,
    learning_hint: Option<LearningHint>,
    learning_loading: bool,
    right_panel_section: RightPanelSection,
    right_panel_collapsed: bool,
    learning_worker: LearningAnalysisWorker,
    learning_debounce: analysis::DebounceTimer,
    analysis_source_snapshot: Option<(u64, u64, Arc<String>)>,
    recent_paths: Vec<PathBuf>,
    start_page_visible: bool,
}

fn execution_reply_is_current(reply_execution_id: u64, active_execution_id: Option<u64>) -> bool {
    active_execution_id == Some(reply_execution_id)
}

#[cfg(test)]
#[path = "../../../tests/learning/app_state_tests.rs"]
mod learning_state_tests;
