use std::collections::HashMap;
use std::ops::Range;

use crate::features::execution::{ExecutionDiagnostic, WorkerIo};
use crate::languages::completion::CompletionAdapter;
use crate::languages::model::{
    Language, ProjectTemplate, SourceDiagnostic, SourceDimension, SourceLineAnalysisOutcome,
};

pub(crate) type DiagnosticAdapter = fn(&str) -> Vec<SourceDiagnostic>;
pub(crate) type SourceLineCodeAdapter = fn(&str, usize) -> String;
pub(crate) type SourceStatementRangeAdapter = fn(&str, usize, usize) -> Option<Range<usize>>;
pub(crate) type BlankCommentAdapter = fn(&str, usize) -> bool;
pub(crate) type LiteralMaskAdapter = fn(&str) -> String;
pub(crate) type ArrayBoundsAdapter =
    fn(&str, &str, &dyn Fn() -> bool) -> Option<HashMap<String, Vec<SourceDimension>>>;
pub(crate) type DebuggerPrefixAdapter = fn(&str, usize, usize) -> Option<String>;
pub(crate) type ExecutionAdapter = fn(&str, &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>>;
pub(crate) type LearningAdapter = fn(&str, usize, &dyn Fn() -> bool) -> SourceLineAnalysisOutcome;

#[derive(Clone, Copy, Debug)]
pub(crate) struct LanguageProfile {
    pub(crate) library_knowledge: Option<
        fn(
            &crate::languages::model::SourceCall,
        ) -> Option<crate::features::learning::catalog::LibraryCallKnowledge>,
    >,
    pub(crate) learning_suggestion: Option<
        fn(&str, usize, crate::features::diagnostics::DiagnosticCategory, &str) -> Option<String>,
    >,
    pub(crate) teaching: &'static crate::features::learning::TeachingRules,
    pub(crate) messages: &'static crate::localization::LearningMessages,
    pub(crate) language: Language,
    pub(crate) key: &'static str,
    pub(crate) display_name: &'static str,
    pub(crate) file_name: &'static str,
    pub(crate) extension: &'static str,
    pub(crate) sample: &'static str,
    pub(crate) lexer: crate::features::source::LexerConfig<'static>,
    pub(crate) case_sensitive_keywords: bool,
    pub(crate) identifier_char: fn(char) -> bool,
    pub(crate) keywords: &'static [&'static str],
    pub(crate) diagnostics: DiagnosticAdapter,
    pub(crate) localized_diagnostic:
        Option<fn(&str, crate::localization::UiLanguage) -> Option<String>>,
    pub(crate) diagnostic_suggestion: Option<fn(&str) -> Option<&'static str>>,
    pub(crate) adapt_syntax_message: Option<fn(&str, &str, usize, usize) -> String>,
    pub(crate) source_line_code: SourceLineCodeAdapter,
    pub(crate) source_statement_range: SourceStatementRangeAdapter,
    pub(crate) is_blank_or_line_comment: BlankCommentAdapter,
    pub(crate) without_literals_and_comments: LiteralMaskAdapter,
    pub(crate) case_sensitive_identifiers: bool,
    pub(crate) declared_array_bounds: Option<ArrayBoundsAdapter>,
    pub(crate) debugger_prefix: Option<DebuggerPrefixAdapter>,
    pub(crate) step_debugging: Option<ExecutionAdapter>,
    pub(crate) completion: Option<&'static CompletionAdapter>,
    pub(crate) execution: ExecutionAdapter,
    pub(crate) learning: Option<LearningAdapter>,
    pub(crate) default_template: ProjectTemplate,
}

pub(crate) fn for_language(language: Language) -> &'static LanguageProfile {
    let profile = match language {
        Language::Portugol => &super::portugol::studio_20::PROFILE,
        Language::Visualg => &super::portugol::visualg::PROFILE,
        Language::Potigol => &super::potigol::PROFILE,
        Language::GPortugol => &super::portugol::g_portugol::PROFILE,
        Language::Calango => &super::calango::PROFILE,
        Language::Mapler => &super::portugol::mapler::PROFILE,
        Language::PseInt => &super::pseint::PROFILE,
        Language::Sl => &super::sl::PROFILE,
        Language::ApCsp => &super::ap_csp::PROFILE,
        Language::Glossa => &super::glossa::PROFILE,
        Language::Cambridge => &super::cambridge::PROFILE,
        Language::AlgoBox => &super::algobox::PROFILE,
        Language::Lse => &super::lse::PROFILE,
    };
    debug_assert_eq!(profile.language, language);
    profile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::execution::WorkerIo;
    use crate::languages::model::{SourceDiagnostic, SourceLineAnalysisOutcome};

    type Diagnostics = fn(&str) -> Vec<SourceDiagnostic>;
    type SourceLineCode = fn(&str, usize) -> String;
    type BlankComment = fn(&str, usize) -> bool;
    type LiteralMask = fn(&str) -> String;
    type ArrayBounds =
        fn(&str, &str, &dyn Fn() -> bool) -> Option<HashMap<String, Vec<SourceDimension>>>;
    type DebuggerPrefix = fn(&str, usize, usize) -> Option<String>;
    type Execution =
        fn(&str, &mut WorkerIo) -> Result<(), Vec<crate::features::execution::ExecutionDiagnostic>>;
    type Learning = fn(&str, usize, &dyn Fn() -> bool) -> SourceLineAnalysisOutcome;
    type ExpectedProfile = (
        Language,
        Diagnostics,
        SourceLineCode,
        BlankComment,
        LiteralMask,
        Option<ArrayBounds>,
        Option<DebuggerPrefix>,
        Execution,
        Option<&'static CompletionAdapter>,
        Option<Learning>,
    );

    #[test]
    fn language_adapters_point_to_their_dialect_implementations() {
        let expected: [ExpectedProfile; 6] = [
            (
                Language::Portugol,
                crate::languages::portugol::studio_20::diagnostics::analyze as Diagnostics,
                crate::languages::portugol::studio_20::syntax_analysis::views::source_line_code
                    as SourceLineCode,
                crate::languages::portugol::studio_20::syntax_analysis::views::is_blank_or_line_comment
                    as BlankComment,
                crate::languages::portugol::studio_20::syntax_analysis::views::without_literals_and_comments
                    as LiteralMask,
                Some(
                    crate::languages::portugol::studio_20::learning::profile_declared_array_bounds
                        as ArrayBounds,
                ),
                Some(
                    crate::languages::portugol::studio_20::syntax_analysis::views::debugger_prefix
                        as DebuggerPrefix,
                ),
                crate::languages::portugol::studio_20::runtime::execute as Execution,
                Some(&crate::languages::portugol::studio_20::completion::ADAPTER),
                Some(crate::languages::portugol::studio_20::learning::profile_adapter as Learning),
            ),
            (
                Language::Visualg,
                crate::languages::portugol::visualg::diagnostics::analyze,
                crate::languages::portugol::visualg::syntax_analysis::views::source_line_code,
                crate::languages::portugol::visualg::syntax_analysis::views::is_blank_or_line_comment,
                crate::languages::portugol::visualg::syntax_analysis::views::without_literals_and_comments,
                Some(crate::languages::portugol::visualg::learning::profile_declared_array_bounds),
                Some(
                    crate::languages::portugol::visualg::syntax_analysis::views::debugger_prefix,
                ),
                crate::languages::portugol::visualg::runtime::execute,
                Some(&crate::languages::portugol::visualg::completion::ADAPTER),
                Some(crate::languages::portugol::visualg::learning::profile_adapter),
            ),
            (
                Language::Potigol,
                crate::languages::potigol::diagnostics::analyze,
                crate::languages::potigol::syntax_analysis::views::source_line_code,
                crate::languages::potigol::syntax_analysis::views::is_blank_or_line_comment,
                crate::languages::potigol::syntax_analysis::views::without_literals_and_comments,
                None,
                Some(crate::languages::potigol::syntax_analysis::views::debugger_prefix),
                crate::languages::potigol::runtime::execute,
                Some(&crate::languages::potigol::completion::ADAPTER),
                Some(crate::languages::potigol::learning::profile_adapter),
            ),
            (
                Language::GPortugol,
                crate::languages::portugol::g_portugol::diagnostics::analyze,
                crate::languages::portugol::g_portugol::syntax_analysis::views::source_line_code,
                crate::languages::portugol::g_portugol::syntax_analysis::views::is_blank_or_line_comment,
                crate::languages::portugol::g_portugol::syntax_analysis::views::without_literals_and_comments,
                Some(
                    crate::languages::portugol::g_portugol::learning::profile_declared_array_bounds
                        as ArrayBounds,
                ),
                Some(
                    crate::languages::portugol::g_portugol::syntax_analysis::views::debugger_prefix,
                ),
                crate::languages::portugol::g_portugol::runtime::execute,
                Some(&crate::languages::portugol::g_portugol::completion::ADAPTER),
                Some(crate::languages::portugol::g_portugol::learning::profile_adapter),
            ),
            (
                Language::Calango,
                crate::languages::calango::diagnostics::analyze,
                crate::languages::calango::syntax_analysis::views::source_line_code,
                crate::languages::calango::syntax_analysis::views::is_blank_or_line_comment,
                crate::languages::calango::syntax_analysis::views::without_literals_and_comments,
                Some(crate::languages::calango::learning::profile_declared_array_bounds),
                Some(crate::languages::calango::syntax_analysis::views::debugger_prefix),
                crate::languages::calango::runtime::execute,
                Some(&crate::languages::calango::completion::ADAPTER),
                Some(crate::languages::calango::learning::profile_adapter),
            ),
            (
                Language::Mapler,
                crate::languages::portugol::mapler::diagnostics::analyze,
                crate::languages::portugol::mapler::syntax_analysis::views::source_line_code,
                crate::languages::portugol::mapler::syntax_analysis::views::is_blank_or_line_comment,
                crate::languages::portugol::mapler::syntax_analysis::views::without_literals_and_comments,
                Some(
                    crate::languages::portugol::mapler::learning::profile_declared_array_bounds
                        as ArrayBounds,
                ),
                Some(crate::languages::portugol::mapler::syntax_analysis::views::debugger_prefix),
                crate::languages::portugol::mapler::runtime::execute,
                Some(&crate::languages::portugol::mapler::completion::ADAPTER),
                Some(crate::languages::portugol::mapler::learning::profile_adapter),
            ),
        ];

        assert_eq!(
            expected.map(|entry| entry.0).as_slice(),
            &Language::ALL[..6]
        );
        for (
            language,
            diagnostics,
            source_line_code,
            is_blank_or_line_comment,
            without_literals_and_comments,
            declared_array_bounds,
            expected_debugger_prefix,
            execution,
            completion,
            expected_learning,
        ) in expected
        {
            let profile = language.profile();
            assert!(
                std::ptr::fn_addr_eq(profile.diagnostics, diagnostics),
                "{language:?}"
            );
            assert!(
                std::ptr::fn_addr_eq(profile.source_line_code, source_line_code),
                "{language:?}"
            );
            assert!(
                std::ptr::fn_addr_eq(profile.is_blank_or_line_comment, is_blank_or_line_comment),
                "{language:?}"
            );
            assert!(
                std::ptr::fn_addr_eq(
                    profile.without_literals_and_comments,
                    without_literals_and_comments
                ),
                "{language:?}"
            );
            match (profile.declared_array_bounds, declared_array_bounds) {
                (Some(actual), Some(expected)) => {
                    assert!(std::ptr::fn_addr_eq(actual, expected), "{language:?}");
                }
                (None, None) => {}
                _ => panic!("array-bound adapter mismatch for {language:?}"),
            }
            match (profile.debugger_prefix, expected_debugger_prefix) {
                (Some(actual), Some(expected)) => {
                    assert!(std::ptr::fn_addr_eq(actual, expected), "{language:?}");
                }
                (None, None) => {}
                _ => panic!("debugger adapter mismatch for {language:?}"),
            }
            assert!(
                std::ptr::fn_addr_eq(profile.execution, execution),
                "{language:?}"
            );
            match (profile.completion, completion) {
                (Some(actual), Some(expected)) => assert!(std::ptr::eq(actual, expected)),
                (None, None) => {}
                _ => panic!("completion adapter mismatch for {language:?}"),
            }
            match (profile.learning, expected_learning) {
                (Some(actual), Some(expected)) => {
                    assert!(std::ptr::fn_addr_eq(actual, expected), "{language:?}");
                }
                (None, None) => {}
                _ => panic!("learning adapter mismatch for {language:?}"),
            }
        }

        for (language, has_library_support) in [
            (Language::Portugol, true),
            (Language::Visualg, false),
            (Language::Potigol, true),
            (Language::GPortugol, false),
            (Language::Calango, false),
            (Language::Mapler, false),
        ] {
            let completion = language.profile().completion.expect("completion adapter");
            assert_eq!(
                completion.library_import_context.is_some(),
                has_library_support
            );
            assert_eq!(completion.libraries.is_some(), has_library_support);
            assert_eq!(completion.library_members.is_some(), has_library_support);
        }
    }

    #[test]
    fn migrated_languages_use_the_shared_adapter_path() {
        let fixtures = [
            (Language::Portugol, "Portugol Studio 2.0"),
            (Language::GPortugol, "G-Portugol"),
            (Language::Calango, "Calango"),
            (Language::Mapler, "Mapler"),
            (Language::Visualg, "VisuAlg"),
            (Language::Potigol, "Potigol Classic"),
            (Language::Potigol, "Potigol Jerimum"),
        ];

        for (language, fixture) in fixtures {
            let profile = language.profile();
            let expected_statement_range: SourceStatementRangeAdapter = match language {
                Language::Portugol => {
                    crate::languages::portugol::studio_20::syntax_analysis::structure::statement_range
                }
                Language::GPortugol => {
                    crate::languages::portugol::g_portugol::syntax_analysis::structure::statement_range
                }
                Language::Calango => {
                    crate::languages::calango::syntax_analysis::structure::statement_range
                }
                Language::Mapler => {
                    crate::languages::portugol::mapler::syntax_analysis::structure::statement_range
                }
                Language::Visualg => {
                    crate::languages::portugol::visualg::syntax_analysis::structure::statement_range
                }
                Language::Potigol => {
                    crate::languages::potigol::syntax_analysis::structure::statement_range
                }
                Language::PseInt | Language::Sl | Language::ApCsp | Language::Glossa | Language::Cambridge | Language::AlgoBox | Language::Lse => unreachable!(),
            };
            assert!(
                std::ptr::fn_addr_eq(profile.source_statement_range, expected_statement_range),
                "{fixture}"
            );

            let actual_debugger = profile
                .debugger_prefix
                .unwrap_or_else(|| panic!("{fixture} needs a debugger adapter"));
            let expected_debugger: DebuggerPrefixAdapter = match language {
                Language::Portugol => {
                    crate::languages::portugol::studio_20::syntax_analysis::views::debugger_prefix
                }
                Language::GPortugol => {
                    crate::languages::portugol::g_portugol::syntax_analysis::views::debugger_prefix
                }
                Language::Calango => {
                    crate::languages::calango::syntax_analysis::views::debugger_prefix
                }
                Language::Mapler => {
                    crate::languages::portugol::mapler::syntax_analysis::views::debugger_prefix
                }
                Language::Visualg => {
                    crate::languages::portugol::visualg::syntax_analysis::views::debugger_prefix
                }
                Language::Potigol => {
                    crate::languages::potigol::syntax_analysis::views::debugger_prefix
                }
                Language::PseInt
                | Language::Sl
                | Language::ApCsp
                | Language::Glossa
                | Language::Cambridge
                | Language::AlgoBox
                | Language::Lse => unreachable!(),
            };
            assert!(
                std::ptr::fn_addr_eq(actual_debugger, expected_debugger),
                "{fixture}"
            );

            let actual_learning = profile
                .learning
                .unwrap_or_else(|| panic!("{fixture} needs a learning adapter"));
            let expected_learning: LearningAdapter = match language {
                Language::Portugol => {
                    crate::languages::portugol::studio_20::learning::profile_adapter
                }
                Language::GPortugol => {
                    crate::languages::portugol::g_portugol::learning::profile_adapter
                }
                Language::Calango => crate::languages::calango::learning::profile_adapter,
                Language::Mapler => crate::languages::portugol::mapler::learning::profile_adapter,
                Language::Visualg => crate::languages::portugol::visualg::learning::profile_adapter,
                Language::Potigol => crate::languages::potigol::learning::profile_adapter,
                Language::PseInt
                | Language::Sl
                | Language::ApCsp
                | Language::Glossa
                | Language::Cambridge
                | Language::AlgoBox
                | Language::Lse => unreachable!(),
            };
            assert!(
                std::ptr::fn_addr_eq(actual_learning, expected_learning),
                "{fixture}"
            );
        }
    }

    fn require_direct_debugger_adapter(_: fn(&str, usize, usize) -> Option<String>) {}

    fn require_direct_learning_adapter(
        _: fn(&str, usize, &dyn Fn() -> bool) -> SourceLineAnalysisOutcome,
    ) {
    }

    #[test]
    fn every_registered_profile_stores_direct_shared_adapter_functions() {
        for language in Language::ALL {
            let profile = language.profile();
            if let Some(adapter) = profile.debugger_prefix {
                require_direct_debugger_adapter(adapter);
            } else {
                assert!(matches!(
                    language,
                    Language::PseInt
                        | Language::Sl
                        | Language::ApCsp
                        | Language::Glossa
                        | Language::Cambridge
                        | Language::AlgoBox
                        | Language::Lse
                ));
            }
            if let Some(adapter) = profile.learning {
                require_direct_learning_adapter(adapter);
            } else {
                assert!(matches!(
                    language,
                    Language::PseInt
                        | Language::Sl
                        | Language::ApCsp
                        | Language::Glossa
                        | Language::Cambridge
                        | Language::AlgoBox
                        | Language::Lse
                ));
            }
        }
    }

    #[test]
    fn debugger_adapters_reject_unknown_columns_for_all_fixture_modes() {
        let fixtures = [
            (
                Language::Portugol,
                "Portugol Studio 2.0",
                "programa { funcao inicio() { escreva(1) } }",
            ),
            (
                Language::GPortugol,
                "G-Portugol",
                "algoritmo teste; início imprima(1); fim",
            ),
            (
                Language::Mapler,
                "Mapler",
                "variaveis\nx: inteiro;\ninicio\nescrever 1;\nfim.",
            ),
            (
                Language::Visualg,
                "VisuAlg",
                "algoritmo \"teste\"\ninicio\nescreval(1)\nfimalgoritmo",
            ),
            (
                Language::Calango,
                "Calango",
                "algoritmo teste;\nprincipal\nescreval(1);\nfimPrincipal",
            ),
            (Language::Potigol, "Potigol Classic", "escreva 1"),
            (
                Language::Potigol,
                "Potigol Jerimum",
                "use \"jerimum\"\nescreva 1",
            ),
        ];

        for (language, fixture, source) in fixtures {
            let debugger = language
                .profile()
                .debugger_prefix
                .expect("all current fixture modes support debugging");
            assert!(
                debugger(source, 1, usize::MAX).is_none(),
                "{fixture} accepted an unknown source column"
            );
        }
    }
}
