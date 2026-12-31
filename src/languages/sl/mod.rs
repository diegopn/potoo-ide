use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod completion;
pub(crate) mod console;
pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
mod messages;
pub(crate) mod runtime;
mod teaching;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_sl_interpreter::LANGUAGE_KEYWORDS;

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::Sl,
    key: "sl",
    display_name: "SL (SLE)",
    file_name: "principal.sl",
    extension: "sl",
    sample: examples::SAMPLE,
    line_endings: crate::features::source::LineEndingPolicy::Universal,
    editor_expression: crate::languages::editor::native_expression!(potoo_sl_interpreter),
    editor_regions: crate::languages::editor::native_regions!(potoo_sl_interpreter),
    editor_lexical_facts: crate::languages::editor::native_lexical_facts!(potoo_sl_interpreter),
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: None,
    source_line_code: crate::languages::editor::native_source_line!(
        potoo_sl_interpreter,
        Universal
    ),
    source_statement_range: crate::languages::support::source_statement_range,
    is_blank_or_line_comment: crate::languages::editor::native_blank_line!(
        potoo_sl_interpreter,
        Universal
    ),
    constant_conditions: Some(crate::languages::editor::native_constant_conditions!(
        potoo_sl_interpreter
    )),
    constant_indices: None,
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::Sl,
};
