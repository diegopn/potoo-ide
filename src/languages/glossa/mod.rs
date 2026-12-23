pub(crate) mod ide;
use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod completion;
#[allow(dead_code)]
mod debug_vm;
pub(crate) mod diagnostic_localization;
pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
pub(crate) mod learning_copy;
mod messages;
pub(crate) mod runtime;
mod semantic;
mod teaching;
pub(crate) mod views;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "ΠΡΟΓΡΑΜΜΑ",
    "ΣΤΑΘΕΡΕΣ",
    "ΜΕΤΑΒΛΗΤΕΣ",
    "ΑΡΧΗ",
    "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
    "ΑΚΕΡΑΙΕΣ",
    "ΠΡΑΓΜΑΤΙΚΕΣ",
    "ΧΑΡΑΚΤΗΡΕΣ",
    "ΛΟΓΙΚΕΣ",
    "ΑΚΕΡΑΙΑ",
    "ΠΡΑΓΜΑΤΙΚΗ",
    "ΧΑΡΑΚΤΗΡΑΣ",
    "ΛΟΓΙΚΗ",
    "ΓΡΑΨΕ",
    "ΔΙΑΒΑΣΕ",
    "ΑΝ",
    "ΤΟΤΕ",
    "ΑΛΛΙΩΣ_ΑΝ",
    "ΑΛΛΙΩΣ",
    "ΤΕΛΟΣ_ΑΝ",
    "ΕΠΙΛΕΞΕ",
    "ΠΕΡΙΠΤΩΣΗ",
    "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ",
    "ΟΣΟ",
    "ΕΠΑΝΑΛΑΒΕ",
    "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ",
    "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ",
    "ΜΕΧΡΙΣ_ΟΤΟΥ",
    "ΓΙΑ",
    "ΑΠΟ",
    "ΜΕΧΡΙ",
    "ΜΕ_ΒΗΜΑ",
    "ΔΙΑΔΙΚΑΣΙΑ",
    "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ",
    "ΣΥΝΑΡΤΗΣΗ",
    "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ",
    "ΚΑΛΕΣΕ",
    "ΑΛΗΘΗΣ",
    "ΨΕΥΔΗΣ",
    "ΟΧΙ",
    "ΚΑΙ",
    "Ή",
    "DIV",
    "MOD",
    "ΗΜ",
    "ΣΥΝ",
    "ΕΦ",
    "Τ_Ρ",
    "ΛΟΓ",
    "Ε",
    "Α_Μ",
    "Α_Τ",
];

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
    lexer: crate::features::source::LexerConfig {
        line_comments: &["!"],
        block_comments: &[],
        quote_rules: &[crate::features::source::QuoteRule {
            escape: None,
            allows_newlines: false,
            ..super::support::SINGLE_QUOTE
        }],
        ..super::support::SLASH_LEXER
    },
    case_sensitive_keywords: false,
    identifier_char: completion::identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: Some(diagnostic_localization::localize_glossa_diagnostic),
    diagnostic_suggestion: Some(diagnostics::suggestion),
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
    default_template: ProjectTemplate::Glossa,
};
