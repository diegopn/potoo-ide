use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

mod checkpoints;
pub(crate) mod completion;
mod debug_trace;
pub(crate) mod diagnostics;
pub(crate) mod examples;
mod input;
pub(crate) mod learning;
mod messages;
mod records;
pub(crate) mod runtime;
mod teaching;

pub(crate) const EDITION: potoo_cambridge_pseudocode_interpreter::Edition =
    potoo_cambridge_pseudocode_interpreter::Edition::Cambridge2027To2029;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "DECLARE",
    "CONSTANT",
    "TYPE",
    "ENDTYPE",
    "ARRAY",
    "OF",
    "INTEGER",
    "REAL",
    "CHAR",
    "STRING",
    "BOOLEAN",
    "DATE",
    "TRUE",
    "FALSE",
    "INPUT",
    "OUTPUT",
    "IF",
    "THEN",
    "ELSE",
    "ENDIF",
    "CASE",
    "OTHERWISE",
    "ENDCASE",
    "FOR",
    "TO",
    "STEP",
    "NEXT",
    "WHILE",
    "ENDWHILE",
    "REPEAT",
    "UNTIL",
    "PROCEDURE",
    "ENDPROCEDURE",
    "FUNCTION",
    "RETURNS",
    "ENDFUNCTION",
    "RETURN",
    "CALL",
    "BYVAL",
    "BYREF",
    "AND",
    "OR",
    "NOT",
    "DIV",
    "MOD",
    "CLASS",
    "ENDCLASS",
    "PUBLIC",
    "PRIVATE",
    "NEW",
    "SUPER",
    "OPENFILE",
    "READFILE",
    "WRITEFILE",
    "CLOSEFILE",
    "EOF",
    "SEEK",
    "GETRECORD",
    "PUTRECORD",
    "READ",
    "WRITE",
    "APPEND",
    "RANDOM",
    "LENGTH",
    "RIGHT",
    "MID",
    "LCASE",
    "UCASE",
    "INT",
    "RAND",
];

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::Cambridge,
    key: "cambridge-pseudocode",
    display_name: "Pseudocódigo Cambridge",
    file_name: "principal.cpseudo",
    extension: "cpseudo",
    sample: examples::SAMPLE,
    lexer: crate::features::source::LexerConfig {
        quote_rules: &[super::support::DOUBLE_QUOTE, super::support::SINGLE_QUOTE],
        ..super::support::SLASH_LEXER
    },
    case_sensitive_keywords: false,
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
    default_template: ProjectTemplate::Cambridge,
};
