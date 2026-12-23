use std::collections::HashSet;

use super::{model::Language, project_templates::ProjectTemplate};

#[test]
fn traced_debuggers_support_continue_and_stop() {
    use crate::features::execution::{ControlAction, ExecutionEvent, start};
    use std::time::Duration;
    for (language, source) in [
        (Language::Cambridge, "DECLARE x : INTEGER\nx <- 2\nOUTPUT x"),
        (
            Language::AlgoBox,
            "VARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nx PREND_LA_VALEUR 2\nAFFICHER* x\nFIN_ALGORITHME",
        ),
        (Language::Lse, "10 X <- 2\n20 AFFICHER X\n30 TERMINER"),
    ] {
        for action in [ControlAction::Continue, ControlAction::Stop] {
            let program = start(source.to_owned(), language, None, None, true);
            assert!(
                matches!(
                    program.events.recv_timeout(Duration::from_secs(5)).unwrap(),
                    ExecutionEvent::Debugger(_)
                ),
                "{language:?}"
            );
            program.control.send(action).unwrap();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert_eq!(stopped, action == ControlAction::Stop, "{language:?}");
                        break;
                    }
                    ExecutionEvent::Output(_) => (),
                    event => panic!("{language:?}: unexpected event {event:?}"),
                }
            }
        }
    }
}

#[test]
fn every_profile_and_starter_has_completion_and_learning() {
    use crate::languages::model::{SourceConstruct, SourceLineAnalysisOutcome};
    for language in Language::ALL {
        let profile = language.profile();
        let completion = profile.completion.expect("completion adapter");
        let catalog = (completion.catalog)();
        assert!(!catalog.keywords.is_empty(), "{language:?}");
        assert!(!catalog.snippets.is_empty(), "{language:?}");
        let learning = profile.learning.expect("learning adapter");
        let recognized = (1..=profile.sample.lines().count()).any(|line| {
            matches!(learning(profile.sample, line, &|| false),
                SourceLineAnalysisOutcome::Complete { analysis: Some(analysis), .. }
                    if analysis.construct != SourceConstruct::Unrecognized)
        });
        assert!(
            recognized,
            "{language:?}: starter has no recognized teaching lines"
        );
    }
    for template in ProjectTemplate::ALL {
        let learning = template.language().profile().learning.unwrap();
        let sample = template.sample();
        let recognized = (1..=sample.lines().count()).any(|line| {
            matches!(learning(sample, line, &|| false),
                SourceLineAnalysisOutcome::Complete { analysis: Some(analysis), .. }
                    if analysis.construct != SourceConstruct::Unrecognized)
        });
        assert!(
            recognized,
            "{template:?}: starter has no recognized teaching lines"
        );
    }
}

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

#[test]
fn every_starter_line_can_be_analyzed_for_learning() {
    use crate::languages::model::SourceLineAnalysisOutcome;

    for template in ProjectTemplate::ALL {
        let source = template.sample();
        let analyze = template
            .language()
            .profile()
            .learning
            .expect("learning adapter");
        for line in 1..=source.lines().count().max(1) {
            assert!(
                !matches!(
                    analyze(source, line, &|| false),
                    SourceLineAnalysisOutcome::Cancelled
                ),
                "{template:?}: line {line}"
            );
        }
    }
}
