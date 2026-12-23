use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

mod checkpoints;
pub(crate) mod completion;
mod debug_flow;
#[cfg(test)]
mod debug_tests;
mod debug_trace;
pub(crate) mod diagnostics;
pub(crate) mod examples;
mod external_trace;
mod graphics;
pub(crate) mod learning;
mod messages;
mod records;
pub(crate) mod runtime;
mod system;
mod teaching;
pub(crate) mod views;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "AFFICHER",
    "LIRE",
    "CHAINE",
    "BOOLEEN",
    "TABLEAU",
    "SI",
    "ALORS",
    "SINON",
    "DEBUT",
    "FIN",
    "ALLER EN",
    "FAIRE",
    "POUR",
    "PAS",
    "JUSQUA",
    "TANT QUE",
    "PAUSE",
    "LIBERER",
    "PROCEDURE",
    "LOCAL",
    "RESULTAT",
    "RETOUR",
    "GARER",
    "CHARGER",
    "SUPPRIMER",
    "EXECUTER",
    "FORME",
    "PAGE",
    "MOTIF",
    "ET",
    "OU",
    "NON",
    ".VRAI.",
    ".FAUX.",
    "RAC",
    "ABS",
    "ENT",
    "SIN",
    "COS",
    "TAN",
    "EXP",
    "LGN",
    "ATG",
    "ALE",
    "ICH",
    "MCH",
    "REP",
    "TMA",
    "TMI",
    "LGR",
    "POS",
    "RCC",
    "DAT",
];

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
    lexer: crate::features::source::LexerConfig {
        line_comments: &["*"],
        line_comment_filter: Some(views::starts_comment),
        block_comments: &[],
        quote_rules: &[
            super::support::DOUBLE_QUOTE,
            crate::features::source::QuoteRule {
                allows_newlines: false,
                ..super::support::SINGLE_QUOTE
            },
        ],
        ..super::support::SLASH_LEXER
    },
    case_sensitive_keywords: false,
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: None,
    source_line_code: views::source_line_code,
    source_statement_range: crate::languages::support::source_statement_range,
    is_blank_or_line_comment: views::is_blank_or_line_comment,
    without_literals_and_comments: views::without_literals_and_comments,
    case_sensitive_identifiers: false,
    declared_array_bounds: None,
    debugger_prefix: None,
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::Lse,
};
