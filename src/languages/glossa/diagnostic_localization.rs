use crate::localization::UiLanguage;

pub(crate) fn localize_glossa_diagnostic(message: &str, language: UiLanguage) -> Option<String> {
    let localized = |id: &str| super::PROFILE.messages.format_id(language.key(), id);
    let exact = match message {
        "expected an expression" => "d-7e27730a12775bc4",
        "expected an identifier" => "d-b30b9bfc2050859f",
        "expected the end of the line" => "d-c1107b2a620ae642",
        "expected a declared data type or ΑΡΧΗ" => "d-44de6820b0a9a967",
        "expected a function result type" => "d-3b50c8683299ddac",
        "expected a Glossa statement" => "d-1937ac441b5a8454",
        "expected a subprogram definition" => "d-eaf444e200e9af07",
        "array extents must be positive integer literals or constants" => "d-e7586687233280f4",
        "array extents must be positive" => "d-e2b3e0b5b88a4d9c",
        "a symbolic constant must have a literal value" => "d-bc1d36bd17e3a679",
        "unexpected end of source inside a block" => "d-d67f4dc88c7b23db",
        "expression nesting exceeds the 256-level parser limit" => "d-166c619cdf5af292",
        "block nesting exceeds the 256-level parser limit" => "d-e64712d73b649f02",
        "invalid integer division" => "d-57b8b2101a3f1b28",
        "invalid integer remainder" => "d-251e9f1704816599",
        "unterminated character literal" => "d-80dfdb0c3f4f9704",
        "a scalar variable cannot be indexed" => "d-3599d2575d243b7d",
        "condition must have logical type" => "d-690349d7df064f10",
        "a counted-loop step cannot be zero" => "d-72d9576695c164f0",
        _ => "",
    };
    if !exact.is_empty() {
        return Some(localized(exact));
    }
    for (prefix, labels) in [
        ("unknown variable or constant ", "d-813f1ebf58ae5cc5"),
        ("unknown variable ", "d-6195e17dbfad0310"),
        ("unknown array ", "d-eae42b2ed2060ade"),
        ("unknown procedure ", "d-541fa734cb4ccfe6"),
        ("unknown function ", "d-eec676f604d700f1"),
    ] {
        if let Some(name) = message.strip_prefix(prefix) {
            return Some(format!("{}: {name}", localized(labels)));
        }
    }
    if let Some(name) = message
        .strip_prefix("variable ")
        .and_then(|s| s.strip_suffix(" is uninitialized"))
    {
        return Some(format!("{}: {name}", localized("d-67024374bcce037b")));
    }
    if let Some((index, bound)) = message
        .strip_prefix("array index ")
        .and_then(|s| s.split_once(" is outside 1..="))
    {
        return Some(format!(
            "{} {index} (1..={bound})",
            localized("d-fc59a0c7a0d42bc1")
        ));
    }
    if let Some(rest) = message.strip_prefix("built-in function ")
        && let Some(name) = rest.strip_suffix(" expects one argument")
    {
        return Some(format!("{name}: {}", localized("d-1fa90fe14115f979")));
    }
    if let Some(name) = message.strip_prefix("argument shape does not match parameter ") {
        return Some(format!("{}: {name}", localized("d-e2d816b5ce6dfb8a")));
    }
    if let Some(rest) = message.strip_prefix("value of type ")
        && let Some((actual, expected)) = rest.split_once(" cannot be assigned to ")
    {
        return Some(format!(
            "{}: {actual} → {expected}",
            localized("d-f1a9aebec3e8c8c2")
        ));
    }
    if let Some(rest) = message.strip_prefix("argument for ")
        && let Some((name, detail)) = rest.split_once(" has type ")
    {
        return Some(format!(
            "{} {name}: {detail}",
            localized("d-fe0c12b78cf008aa")
        ));
    }
    if let Some(rest) = message.strip_prefix("expected ")
        && let Some((expected, actual)) = rest.split_once(" array index(es), received ")
    {
        return Some(format!(
            "{}: {expected}; {}: {actual}",
            localized("d-af3fdc4ad01c2743"),
            localized("d-91ca92ec46965a19")
        ));
    }
    if let Some(rest) = message.strip_suffix(" cannot be assigned")
        && let Some(name) = rest.strip_prefix("constant ")
    {
        return Some(format!("{}: {name}", localized("d-cf289bbb1bbb7b02")));
    }
    if let Some(rest) = message.strip_suffix(" is not a procedure") {
        return Some(format!("{}: {rest}", localized("d-c64ca24bd1241d57")));
    }
    if let Some(rest) = message.strip_suffix(" is not a function") {
        return Some(format!("{}: {rest}", localized("d-df46c7e750b73119")));
    }
    if let Some((name, detail)) = message.split_once(" expects ")
        && let Some((expected, actual)) = detail.split_once(" argument(s), received ")
    {
        return Some(format!(
            "{name}: {} {expected}, {} {actual}",
            localized("d-1d90d6ee4e7ab3a8"),
            localized("d-91ca92ec46965a19")
        ));
    }
    None
}

#[cfg(test)]
mod glossa_localization_tests {
    use super::*;

    #[test]
    fn recognized_messages_preserve_greek_names_in_every_locale() {
        for language in UiLanguage::ALL {
            let message = "unknown variable ή_τιμή";
            let translated = localize_glossa_diagnostic(message, language)
                .expect("recognized variable diagnostic");
            assert!(
                translated.ends_with(": ή_τιμή"),
                "{language:?}: {translated}"
            );
            assert!(
                localize_glossa_diagnostic("unrecognized diagnostic: ή_τιμή", language).is_none()
            );
        }
    }

    #[test]
    fn parser_messages_are_localized_without_losing_the_original_meaning() {
        for (source, expected) in [
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ (\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Se esperaba una expresión.",
            ),
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΛΑΘΟΣ: x\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Se esperaba un tipo de dato o ΑΡΧΗ.",
            ),
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[0]\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Las dimensiones deben ser positivas.",
            ),
        ] {
            let diagnostics = crate::languages::glossa::diagnostics::analyze(source);
            let message = &diagnostics[0].message;
            assert_eq!(
                localize_glossa_diagnostic(message, UiLanguage::Spanish).as_deref(),
                Some(expected),
                "{message}"
            );
            assert!(localize_glossa_diagnostic(message, UiLanguage::Portuguese).is_some());
            assert!(localize_glossa_diagnostic(message, UiLanguage::English).is_some());
        }
    }
}
