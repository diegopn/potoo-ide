pub(crate) mod ide;
use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod classic;
pub(crate) mod completion;
pub(crate) mod diagnostics;
pub(crate) mod jerimum;
pub(crate) mod learning;
pub(crate) mod learning_catalog;
mod messages;
pub(crate) mod runtime;
pub(crate) mod syntax_analysis;
mod teaching;

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    teaching: &teaching::RULES,
    library_knowledge: Some(learning_catalog::lookup_library_call),
    learning_suggestion: Some(diagnostics::learning_suggestion),
    language: Language::Potigol,
    key: "potigol",
    display_name: "Potigol",
    file_name: "principal.poti",
    extension: "poti",
    sample: classic::examples::SAMPLE,
    lexer: syntax_analysis::lexer::CONFIG,
    case_sensitive_keywords: true,
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: completion::LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: Some(diagnostics::adapt_message),
    source_line_code: syntax_analysis::views::source_line_code,
    source_statement_range: syntax_analysis::structure::statement_range,
    is_blank_or_line_comment: syntax_analysis::views::is_blank_or_line_comment,
    without_literals_and_comments: syntax_analysis::views::without_literals_and_comments,
    case_sensitive_identifiers: true,
    declared_array_bounds: None,
    debugger_prefix: Some(syntax_analysis::views::debugger_prefix),
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::PotigolClassic,
};
