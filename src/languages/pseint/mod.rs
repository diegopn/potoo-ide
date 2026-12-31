use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod completion;
pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
mod messages;
pub(crate) mod runtime;
mod teaching;

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = potoo_pseint_interpreter::LANGUAGE_KEYWORDS;

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::PseInt,
    key: "pseint",
    display_name: "PSeInt",
    file_name: "principal.psc",
    extension: "psc",
    sample: examples::SAMPLE,
    line_endings: crate::features::source::LineEndingPolicy::LfOnly,
    editor_expression: crate::languages::editor::native_expression!(potoo_pseint_interpreter),
    editor_regions: crate::languages::editor::native_regions!(potoo_pseint_interpreter),
    editor_lexical_facts: crate::languages::editor::native_lexical_facts!(potoo_pseint_interpreter),
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: None,
    source_line_code: crate::languages::editor::native_source_line!(
        potoo_pseint_interpreter,
        LfOnly
    ),
    source_statement_range: crate::languages::support::source_statement_range,
    is_blank_or_line_comment: crate::languages::editor::native_blank_line!(
        potoo_pseint_interpreter,
        LfOnly
    ),
    constant_conditions: Some(crate::languages::editor::native_constant_conditions!(
        potoo_pseint_interpreter
    )),
    constant_indices: None,
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::PseInt,
};

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn default_profile_accepts_mixed_case_and_exposes_supported_commands() {
        let source = "aLgOrItMo prueba\n dEfInIr x CoMo EnTeRo\n x <- 3\n SeGuN x HaCeR\n  CaSo 3: MoStRaR x\n  De OtRo MoDo: EsCrIbIr 0\n FiNsEgUn\nFiNaLgOrItMo";
        assert!(potoo_pseint_interpreter::check(source).is_ok());
        let catalog = (completion::ADAPTER.catalog)();
        assert_eq!(catalog.keywords, LANGUAGE_KEYWORDS);
        for keyword in [
            "Segun",
            "Dimension",
            "EsperarTecla",
            "LimpiarPantalla",
            "SubProceso",
        ] {
            assert!(catalog.keywords.contains(&keyword), "{keyword}");
        }
        for function in ["AZAR", "ALEATORIO", "CONCATENAR", "CONVERTIRATEXTO"] {
            assert!(catalog.functions.contains(&function), "{function}");
        }
    }

    #[test]
    fn masks_only_profile_comments_and_both_string_delimiters() {
        let source = "Escribir 'hola', \"mundo\" // oculto\n/* código */";
        let masked =
            (crate::languages::editor::native_masked_source!(potoo_pseint_interpreter))(source);
        assert!(!masked.contains("hola"));
        assert!(!masked.contains("mundo"));
        assert!(!masked.contains("oculto"));
        assert!(masked.contains("/* código */"));
        assert!((PROFILE.is_blank_or_line_comment)("// comentário", 1));
        assert!(!(PROFILE.is_blank_or_line_comment)("# código", 1));
    }
}
