use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod completion;
#[cfg(test)]
mod debug_tests;
pub(crate) mod diagnostics;
pub(crate) mod examples;
mod graphics;
pub(crate) mod learning;
mod messages;
mod records;
pub(crate) mod runtime;
mod system;
mod teaching;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_lse_interpreter::LANGUAGE_KEYWORDS;

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::Lse,
    key: "lse",
    display_name: "LSE",
    file_name: "principal.lse",
    extension: "lse",
    sample: examples::SAMPLE,
    line_endings: crate::features::source::LineEndingPolicy::Universal,
    editor_expression: crate::languages::editor::native_expression!(potoo_lse_interpreter),
    editor_regions: crate::languages::editor::native_regions!(potoo_lse_interpreter),
    editor_lexical_facts: crate::languages::editor::native_lexical_facts!(potoo_lse_interpreter),
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: None,
    source_line_code: crate::languages::editor::native_source_line!(
        potoo_lse_interpreter,
        Universal
    ),
    source_statement_range: crate::languages::support::source_statement_range,
    is_blank_or_line_comment: crate::languages::editor::native_blank_line!(
        potoo_lse_interpreter,
        Universal
    ),
    constant_conditions: Some(crate::languages::editor::native_constant_conditions!(
        potoo_lse_interpreter
    )),
    constant_indices: Some(crate::languages::editor::native_constant_indices!(
        potoo_lse_interpreter
    )),
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::Lse,
};
