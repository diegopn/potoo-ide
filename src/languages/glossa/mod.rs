pub(crate) mod ide;
use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

mod analysis_cache;
pub(crate) mod completion;
pub(crate) mod diagnostic_localization;
pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
pub(crate) mod learning_copy;
mod messages;
pub(crate) mod runtime;
mod teaching;
#[cfg(test)]
pub(crate) mod views;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_glossa_interpreter::LANGUAGE_KEYWORDS;

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::Glossa,
    key: "glossa",
    display_name: "Glossa",
    file_name: "principal.glossa",
    extension: "glossa",
    sample: examples::SAMPLE,
    line_endings: crate::features::source::LineEndingPolicy::Universal,
    editor_expression: crate::languages::editor::native_expression!(potoo_glossa_interpreter),
    editor_regions: crate::languages::editor::native_regions!(potoo_glossa_interpreter),
    editor_lexical_facts: crate::languages::editor::native_lexical_facts!(potoo_glossa_interpreter),
    identifier_char: completion::identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: Some(diagnostic_localization::localize_glossa_diagnostic),
    diagnostic_suggestion: Some(diagnostics::suggestion),
    adapt_syntax_message: None,
    source_line_code: crate::languages::editor::native_source_line!(
        potoo_glossa_interpreter,
        Universal
    ),
    source_statement_range: crate::languages::support::source_statement_range,
    is_blank_or_line_comment: crate::languages::editor::native_blank_line!(
        potoo_glossa_interpreter,
        Universal
    ),
    constant_conditions: None,
    constant_indices: None,
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::Glossa,
};
