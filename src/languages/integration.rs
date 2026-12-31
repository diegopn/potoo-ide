use std::path::{Path, PathBuf};

use crate::language_api::{Language, PrepareLearning};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum WorkspaceTool {
    #[default]
    None,
    GamePreview,
    RobotSimulator,
}

pub(crate) struct LegacyOpen {
    pub(crate) extension: &'static str,
    pub(crate) title: &'static str,
    pub(crate) question: &'static str,
    pub(crate) detail: &'static str,
    pub(crate) action: &'static str,
}

pub(crate) struct Integration {
    pub(crate) contextual_sample: Option<fn(&str, crate::features::robot::RobotWorld) -> String>,
    pub(crate) prepare_learning: Option<PrepareLearning>,
    pub(crate) release_cached_analysis: Option<fn()>,
    pub(crate) normalize_syntax: bool,
    pub(crate) expected_context: Option<fn(&str) -> Option<(&'static str, &'static str)>>,
    pub(crate) suggestion_key: Option<fn(&str) -> Option<&'static str>>,
    pub(crate) diagnostic_translation: Option<fn(&str) -> Option<(&'static str, &'static str)>>,
    pub(crate) last_code_location: Option<fn(&str, usize) -> Option<(usize, usize)>>,
    pub(crate) save_path: Option<fn(&Path) -> Option<PathBuf>>,
    pub(crate) protect_existing_save: Option<fn(&Path, &Path) -> bool>,
    pub(crate) suggested_name: Option<fn(&Path) -> Option<String>>,
    pub(crate) legacy_open: Option<&'static LegacyOpen>,
    pub(crate) tool: WorkspaceTool,
}

pub(crate) const DEFAULT: Integration = Integration {
    contextual_sample: None,
    prepare_learning: None,
    release_cached_analysis: None,
    normalize_syntax: true,
    expected_context: None,
    suggestion_key: None,
    diagnostic_translation: None,
    last_code_location: None,
    save_path: None,
    protect_existing_save: None,
    suggested_name: None,
    legacy_open: None,
    tool: WorkspaceTool::None,
};

/// Registration only. Behavior is owned by the corresponding integration.
pub(crate) fn for_language(language: Language) -> &'static Integration {
    use super::{ap_csp, glossa, portugol, potigol};
    match language {
        Language::Portugol => &portugol::studio_20::ide::INTEGRATION,
        Language::Visualg => &portugol::visualg::ide::INTEGRATION,
        Language::Mapler => &portugol::mapler::ide::INTEGRATION,
        Language::Glossa => &glossa::ide::INTEGRATION,
        Language::Potigol => &potigol::ide::INTEGRATION,
        Language::ApCsp => &ap_csp::ide::INTEGRATION,
        _ => &DEFAULT,
    }
}

pub(crate) fn release_cached_analysis(language: Language) {
    if let Some(release) = for_language(language).release_cached_analysis {
        release();
    }
}

pub(crate) fn legacy_language(path: &Path) -> Option<(Language, &'static LegacyOpen)> {
    let extension = path.extension()?.to_str()?;
    Language::ALL.into_iter().find_map(|language| {
        let open = for_language(language).legacy_open?;
        extension
            .eq_ignore_ascii_case(open.extension)
            .then_some((language, open))
    })
}
