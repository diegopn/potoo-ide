use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod completion;
mod debug_trace;
pub(crate) mod diagnostics;
pub(crate) mod examples;
mod formulas;
pub(crate) mod learning;
mod messages;
pub(crate) mod runtime;
mod teaching;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "VARIABLES",
    "EST_DU_TYPE",
    "NOMBRE",
    "CHAINE",
    "LISTE",
    "DEBUT_ALGORITHME",
    "FIN_ALGORITHME",
    "PREND_LA_VALEUR",
    "LIRE",
    "AFFICHER",
    "AFFICHER*",
    "AFFICHERCALCUL",
    "AFFICHERCALCUL*",
    "SI",
    "ALORS",
    "DEBUT_SI",
    "SINON",
    "DEBUT_SINON",
    "FIN_SI",
    "POUR",
    "ALLANT_DE",
    "A",
    "DEBUT_POUR",
    "FIN_POUR",
    "TANT_QUE",
    "FAIRE",
    "DEBUT_TANT_QUE",
    "FIN_TANT_QUE",
    "FONCTION",
    "VARIABLES_FONCTION",
    "DEBUT_FONCTION",
    "FIN_FONCTION",
    "RENVOYER",
    "APPELER_FONCTION",
    "VRAI",
    "FAUX",
    "ET",
    "OU",
    "PAUSE",
    "TRACER_POINT",
    "TRACER_SEGMENT",
    "EFFACER_GRAPHIQUE",
];

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::AlgoBox,
    key: "algobox",
    display_name: "AlgoBox",
    file_name: "principal.algobox",
    extension: "algobox",
    sample: examples::SAMPLE,
    lexer: super::support::SLASH_LEXER,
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
    default_template: ProjectTemplate::AlgoBox,
};
