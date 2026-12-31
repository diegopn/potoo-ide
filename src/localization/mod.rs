mod locale;
pub(crate) use locale::UiLanguage;

use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use unic_langid::LanguageIdentifier;

pub(crate) struct Catalog {
    bundle: FluentBundle<FluentResource>,
}

impl Catalog {
    pub(crate) fn new(locale: &str, source: &str) -> Result<Self, String> {
        let locale: LanguageIdentifier = locale.parse().map_err(|error| format!("{error}"))?;
        let resource = FluentResource::try_new(source.to_owned())
            .map_err(|(_, errors)| format!("{errors:?}"))?;
        let mut bundle = FluentBundle::new_concurrent(vec![locale]);
        bundle.set_use_isolating(false);
        bundle
            .add_resource(resource)
            .map_err(|errors| format!("{errors:?}"))?;
        Ok(Self { bundle })
    }

    pub(crate) fn format(&self, id: &str, args: Option<&FluentArgs<'_>>) -> Result<String, String> {
        let message = self
            .bundle
            .get_message(id)
            .ok_or_else(|| format!("Missing message: {id}"))?;
        let value = message
            .value()
            .ok_or_else(|| format!("Missing value: {id}"))?;
        let mut errors = Vec::new();
        let text = self
            .bundle
            .format_pattern(value, args, &mut errors)
            .into_owned();
        if !errors.is_empty() {
            return Err(format!("{id}: {errors:?}"));
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn localization_sample_validates_parameters_and_plural() {
        let source = r#"
welcome = Hello, { $name }.
items = { $count ->
    [one] One item
   *[other] { $count } items
}
"#;
        let start = Instant::now();
        let catalog = Catalog::new("en", source).unwrap();
        eprintln!(
            "catalog bytes: {}, load: {:?}",
            source.len(),
            start.elapsed()
        );
        let mut args = FluentArgs::new();
        args.set("name", "Student");
        assert_eq!(
            catalog.format("welcome", Some(&args)).unwrap(),
            "Hello, Student."
        );
        args.set("count", 1);
        assert_eq!(catalog.format("items", Some(&args)).unwrap(), "One item");
        args.set("count", 2);
        assert_eq!(catalog.format("items", Some(&args)).unwrap(), "2 items");
        assert!(catalog.format("missing", None).is_err());
        assert!(Catalog::new("en", "duplicate = A\nduplicate = B").is_err());
    }
}

fn message_number(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

struct InterfaceCatalog {
    locale: &'static str,
    source: &'static str,
    bundle: std::sync::OnceLock<Catalog>,
    messages: std::collections::HashMap<u64, InterfaceMessage>,
}

struct InterfaceMessage {
    literal: &'static str,
    formatted: std::sync::OnceLock<String>,
}

fn interface_catalog(index: usize) -> &'static InterfaceCatalog {
    static CATALOGS: [std::sync::OnceLock<InterfaceCatalog>; 8] = [
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
        std::sync::OnceLock::new(),
    ];
    CATALOGS[index].get_or_init(|| {
        let (locale, source) = [
            ("en", include_str!("../../data/locales/en/ui.ftl")),
            ("pt-BR", include_str!("../../data/locales/pt-BR/ui.ftl")),
            ("es", include_str!("../../data/locales/es/ui.ftl")),
            ("fr", include_str!("../../data/locales/fr/ui.ftl")),
            ("ru", include_str!("../../data/locales/ru/ui.ftl")),
            ("ar", include_str!("../../data/locales/ar/ui.ftl")),
            ("de", include_str!("../../data/locales/de/ui.ftl")),
            ("el", include_str!("../../data/locales/el/ui.ftl")),
        ][index];
        let mut messages = std::collections::HashMap::new();
        for line in source.lines().filter(|line| !line.is_empty()) {
            let (id, literal) = line
                .split_once(" = ")
                .expect("single-line interface message");
            let number = u64::from_str_radix(id.strip_prefix("m-").expect("message prefix"), 16)
                .expect("valid message number");
            assert!(
                messages
                    .insert(
                        number,
                        InterfaceMessage {
                            literal,
                            formatted: std::sync::OnceLock::new(),
                        }
                    )
                    .is_none(),
                "duplicate message number"
            );
        }
        InterfaceCatalog {
            locale,
            source,
            bundle: std::sync::OnceLock::new(),
            messages,
        }
    })
}

impl InterfaceCatalog {
    fn format(&self, number: u64) -> Result<&str, String> {
        let message = self
            .messages
            .get(&number)
            .ok_or_else(|| "Missing message".to_owned())?;
        if !message.literal.contains('{') {
            return Ok(message.literal);
        }
        let bundle = self.bundle.get_or_init(|| {
            Catalog::new(self.locale, self.source).expect("valid interface catalog")
        });
        if let Some(text) = message.formatted.get() {
            return Ok(text);
        }
        let text = bundle.format(&format!("m-{number:016x}"), None)?;
        Ok(message.formatted.get_or_init(|| text))
    }
}

pub(crate) fn interface_text(locale: &str, source_key: &str) -> Option<&'static str> {
    let index = match locale {
        "pt-BR" => 1,
        "es" => 2,
        "fr" => 3,
        "ru" => 4,
        "ar" => 5,
        "de" => 6,
        "el" => 7,
        _ => 0,
    };
    let number = message_number(source_key);
    interface_catalog(index)
        .format(number)
        .or_else(|_| interface_catalog(0).format(number))
        .ok()
}

pub(crate) fn diagnostic_text(locale: &str, english: &str) -> Option<String> {
    static CATALOGS: [std::sync::OnceLock<Catalog>; 5] = [const { std::sync::OnceLock::new() }; 5];
    let (index, name, source) = match locale {
        "fr" => (
            0,
            "fr",
            include_str!("../../data/locales/fr/diagnostics.ftl"),
        ),
        "ru" => (
            1,
            "ru",
            include_str!("../../data/locales/ru/diagnostics.ftl"),
        ),
        "ar" => (
            2,
            "ar",
            include_str!("../../data/locales/ar/diagnostics.ftl"),
        ),
        "de" => (
            3,
            "de",
            include_str!("../../data/locales/de/diagnostics.ftl"),
        ),
        "el" => (
            4,
            "el",
            include_str!("../../data/locales/el/diagnostics.ftl"),
        ),
        _ => return None,
    };
    let catalog = CATALOGS[index]
        .get_or_init(|| Catalog::new(name, source).expect("valid diagnostic catalog"));
    let id = format!("d-{:016x}", message_number(english));
    let translated = catalog.format(&id, None).ok()?;
    // Context fragments are appended to a quoted token.
    Some(if english.starts_with(' ') {
        format!(" {}", translated.trim())
    } else {
        translated
    })
}

#[cfg(test)]
mod interface_tests {
    use super::*;

    fn ids(source: &str) -> std::collections::BTreeSet<&str> {
        source
            .lines()
            .filter_map(|line| line.split_once(" = ").map(|(id, _)| id))
            .filter(|id| id.starts_with("m-") || id.starts_with("g-") || id.starts_with("d-"))
            .collect()
    }

    #[test]
    fn interface_catalogs_have_english_and_all_translations() {
        let sources = [
            include_str!("../../data/locales/en/ui.ftl"),
            include_str!("../../data/locales/pt-BR/ui.ftl"),
            include_str!("../../data/locales/es/ui.ftl"),
            include_str!("../../data/locales/fr/ui.ftl"),
            include_str!("../../data/locales/ru/ui.ftl"),
            include_str!("../../data/locales/ar/ui.ftl"),
            include_str!("../../data/locales/de/ui.ftl"),
            include_str!("../../data/locales/el/ui.ftl"),
        ];
        let expected = ids(sources[0]);
        for (index, (locale, source)) in ["en", "pt-BR", "es", "fr", "ru", "ar", "de", "el"]
            .into_iter()
            .zip(sources)
            .enumerate()
        {
            assert_eq!(ids(source), expected, "{locale}");
            let catalog = Catalog::new(locale, source).unwrap();
            for id in &expected {
                let formatted = catalog.format(id, None).unwrap();
                assert!(!formatted.is_empty(), "{locale}: {id}");
                let number = u64::from_str_radix(&id[2..], 16).unwrap();
                assert_eq!(
                    interface_catalog(index).format(number).unwrap(),
                    formatted,
                    "{locale}: {id}"
                );
            }
        }
        let _ = interface_catalog(0);
        for number in include_str!("../../data/locales/ids.txt").lines() {
            let id = format!("m-{number}");
            assert!(expected.contains(id.as_str()), "{id}");
        }
    }

    #[test]
    fn diagnostic_catalogs_cover_reference_messages() {
        let reference = include_str!("../../data/locales/en/diagnostics.ftl");
        let expected = ids(reference);
        let sources = [
            ("fr", include_str!("../../data/locales/fr/diagnostics.ftl")),
            ("ru", include_str!("../../data/locales/ru/diagnostics.ftl")),
            ("ar", include_str!("../../data/locales/ar/diagnostics.ftl")),
            ("de", include_str!("../../data/locales/de/diagnostics.ftl")),
            ("el", include_str!("../../data/locales/el/diagnostics.ftl")),
        ];
        for (locale, source) in sources {
            assert_eq!(ids(source), expected, "{locale}");
            let catalog = Catalog::new(locale, source).unwrap();
            for id in &expected {
                let translated = catalog.format(id, None).unwrap();
                assert!(!translated.is_empty(), "{locale}: {id}");
                if *id == "d-62682e0f76b52169" {
                    assert!(translated.contains("%name%"), "{locale}: {id}");
                }
            }
        }
        for line in reference.lines() {
            let (id, english) = line.split_once(" = ").unwrap();
            assert_eq!(id, format!("d-{:016x}", message_number(english)));
            for (locale, _) in sources {
                assert!(diagnostic_text(locale, english).is_some(), "{locale}: {id}");
            }
        }
    }

    #[test]
    fn learning_catalogs_are_complete_and_independent_for_every_profile() {
        for language in crate::languages::model::Language::ALL {
            let messages = language.profile().messages;
            let expected = ids(messages.sources[0]);
            assert!(!expected.is_empty(), "{language:?}");
            for (locale, source) in ["en", "pt-BR", "es", "fr", "ru", "ar", "de", "el"]
                .into_iter()
                .zip(messages.sources)
            {
                assert_eq!(ids(source), expected, "{language:?}: {locale}");
                let catalog = Catalog::new(locale, source).unwrap();
                for id in &expected {
                    assert!(
                        !catalog.format(id, None).unwrap().is_empty(),
                        "{language:?}: {locale}: {id}"
                    );
                }
                for part in include_str!("../features/learning/presentation.rs").split('"') {
                    if part.starts_with("m-") && part.len() == 18 {
                        assert!(
                            catalog.format(part, None).is_ok(),
                            "{language:?}: {locale}: {part}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn missing_learning_translation_falls_back_to_english() {
        let messages = LearningMessages::new(["m-example = English", "", "", "", "", "", "", ""]);
        assert_eq!(messages.format_id("es", "m-example"), "English");
        assert_eq!(messages.format_id("unknown", "m-example"), "English");
        assert_eq!(
            messages.format_id("es", "missing"),
            "Translation unavailable."
        );
    }
}

pub(crate) struct LearningMessages {
    sources: [&'static str; 8],
    catalogs: [std::sync::OnceLock<Catalog>; 8],
}

impl std::fmt::Debug for LearningMessages {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("LearningMessages")
    }
}

impl LearningMessages {
    pub(crate) const fn new(sources: [&'static str; 8]) -> Self {
        Self {
            sources,
            catalogs: [
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
                std::sync::OnceLock::new(),
            ],
        }
    }

    fn catalog(&self, locale: &str) -> &Catalog {
        let (index, name) = match locale {
            "pt-BR" => (1, "pt-BR"),
            "es" => (2, "es"),
            "fr" => (3, "fr"),
            "ru" => (4, "ru"),
            "ar" => (5, "ar"),
            "de" => (6, "de"),
            "el" => (7, "el"),
            _ => (0, "en"),
        };
        self.catalogs[index].get_or_init(|| {
            Catalog::new(name, self.sources[index]).expect("valid learning catalog")
        })
    }

    pub(crate) fn format_id(&self, locale: &str, id: &str) -> String {
        self.catalog(locale)
            .format(id, None)
            .or_else(|_| self.catalog("en").format(id, None))
            .unwrap_or_else(|_| "Translation unavailable.".to_owned())
    }
}
