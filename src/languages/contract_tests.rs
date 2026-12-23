use std::collections::HashSet;

use super::{model::Language, project_templates::ProjectTemplate};

#[test]
fn profiles_preserve_identity_templates_and_capabilities() {
    let mut keys = HashSet::new();
    let mut extensions = HashSet::new();
    for language in Language::ALL {
        let profile = language.profile();
        assert_eq!(profile.language, language);
        assert!(keys.insert(profile.key), "{language:?}: duplicate key");
        assert!(
            extensions.insert(profile.extension),
            "{language:?}: duplicate extension"
        );
        assert_eq!(
            ProjectTemplate::default_for_language(language).language(),
            language
        );
        assert_eq!(
            Language::from_path(std::path::Path::new(profile.file_name)),
            Some(language),
            "{language:?}"
        );
        assert!(!profile.sample.trim().is_empty(), "{language:?}");
        if let Some(completion) = profile.completion {
            let catalog = (completion.catalog)();
            assert!(
                catalog.keywords.iter().all(|word| !word.is_empty()),
                "{language:?}"
            );
            assert!(
                catalog.functions.iter().all(|word| !word.is_empty()),
                "{language:?}"
            );
            assert!(
                catalog
                    .snippets
                    .iter()
                    .all(|snippet| !snippet.text.is_empty()),
                "{language:?}"
            );
            let _ = (completion.declared_identifiers)(profile.sample, 0);
        }
        if let Some(learn) = profile.learning {
            let _ = learn(profile.sample, 1, &|| false);
            assert!(
                matches!(
                    learn(profile.sample, 1, &|| true),
                    crate::languages::model::SourceLineAnalysisOutcome::Cancelled
                ),
                "{language:?}: cancellation"
            );
        }
    }
    assert_eq!(ProjectTemplate::ALL.len(), 14);
    for template in ProjectTemplate::ALL {
        assert!(keys.contains(template.language().key()));
        assert!(!template.sample().trim().is_empty(), "{template:?}");
    }
}
