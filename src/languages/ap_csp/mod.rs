pub(crate) mod ide;
use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod completion;
pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
mod messages;
pub(crate) mod runtime;
mod teaching;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "DISPLAY",
    "INPUT",
    "RANDOM",
    "LENGTH",
    "APPEND",
    "INSERT",
    "REMOVE",
    "CAN_MOVE",
    "MOVE_FORWARD",
    "ROTATE_LEFT",
    "ROTATE_RIGHT",
    "IF",
    "ELSE",
    "REPEAT",
    "UNTIL",
    "WHILE",
    "FOR",
    "EACH",
    "IN",
    "PROCEDURE",
    "RETURN",
    "TRUE",
    "FALSE",
    "AND",
    "OR",
    "NOT",
];

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::ApCsp,
    key: "ap-csp",
    display_name: "Pseudocódigo AP CSP",
    file_name: "principal.apcsp",
    extension: "apcsp",
    sample: examples::SAMPLE,
    lexer: super::support::SLASH_LEXER,
    case_sensitive_keywords: true,
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: None,
    source_line_code: crate::languages::support::source_line_code,
    source_statement_range: crate::languages::support::source_statement_range,
    is_blank_or_line_comment: crate::languages::support::is_blank_or_line_comment,
    without_literals_and_comments: crate::languages::support::without_literals_and_comments,
    case_sensitive_identifiers: false,
    declared_array_bounds: None,
    debugger_prefix: None,
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::ApCsp,
};
