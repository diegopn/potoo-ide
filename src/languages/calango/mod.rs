use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

mod analysis_cache;
pub(crate) mod completion;
pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
mod messages;
pub(crate) mod runtime;
pub(crate) mod syntax_analysis;
mod teaching;

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::Calango,
    key: "calango",
    display_name: "Calango",
    file_name: "principal.clg",
    extension: "clg",
    sample: examples::SAMPLE,
    line_endings: crate::features::source::LineEndingPolicy::LfOnly,
    editor_expression: crate::languages::editor::native_expression!(potoo_calango_interpreter),
    editor_regions: crate::languages::editor::native_regions!(potoo_calango_interpreter),
    editor_lexical_facts: crate::languages::editor::native_lexical_facts!(
        potoo_calango_interpreter
    ),
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: completion::LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: None,
    source_line_code: syntax_analysis::views::source_line_code,
    source_statement_range: syntax_analysis::structure::statement_range,
    is_blank_or_line_comment: syntax_analysis::views::is_blank_or_line_comment,
    constant_conditions: Some(crate::languages::editor::native_constant_conditions!(
        potoo_calango_interpreter
    )),
    constant_indices: Some(crate::languages::editor::native_constant_indices!(
        potoo_calango_interpreter
    )),
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::Calango,
};
