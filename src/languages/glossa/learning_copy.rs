use crate::features::learning::{LearningHint, LearningTopic};
use crate::localization::UiLanguage;

type Translations = &'static str;

fn localize(id: Translations, language: UiLanguage) -> String {
    crate::languages::model::Language::Glossa
        .profile()
        .messages
        .format_id(language.key(), id)
}

// Match complete identifiers even when whitespace separates the name and '('.
fn has_function(expression: &str, function: &str) -> bool {
    let masked = crate::languages::glossa::views::without_literals_and_comments(expression);
    let mut rest = masked.as_str();
    while let Some(start) = rest.find(|c: char| c.is_alphabetic() || c == '_') {
        rest = &rest[start..];
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        if word.to_uppercase() == function && tail.trim_start().starts_with('(') {
            return true;
        }
        rest = tail;
    }
    false
}

fn base_copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    if matches!(
        hint.topic,
        LearningTopic::Function | LearningTopic::Procedure
    ) {
        let name = hint.name.as_deref().unwrap_or("?");
        let params = hint
            .parameters
            .iter()
            .map(|p| {
                crate::features::learning::format_learning_symbol(
                    p,
                    crate::languages::model::Language::Glossa,
                    language,
                    true,
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let (description, concept, experiment) = if hint.topic == LearningTopic::Function {
            (
                "g-28d688ef88119588",
                "g-07321ef8484e5c07",
                "g-76450c272540b43c",
            )
        } else {
            (
                "g-6cceba6845d2dd59",
                "g-93b6b6f255a32c58",
                "g-9482ce2bf832a799",
            )
        };
        let signature = match hint.return_type.as_deref() {
            Some(result) => format!("{name}({params}): {result}"),
            None => format!("{name}({params})"),
        };
        return Some((
            format!("{signature} — {}", localize(description, language)),
            localize(concept, language),
            localize(experiment, language),
        ));
    }
    if hint.topic == LearningTopic::Variable {
        if hint.variables.iter().any(|variable| variable.is_constant) {
            return Some((
                localize("g-9ac67786e8e091a2", language),
                localize("g-decfb8dd2bece388", language),
                localize("g-ed3c29367ec1a637", language),
            ));
        }
        let ty = hint
            .variables
            .first()
            .map(|v| v.type_name.as_str())
            .unwrap_or("?");
        let meaning = match ty.to_uppercase().as_str() {
            "ΑΚΕΡΑΙΕΣ" => "g-5264e4269c66d85b",
            "ΠΡΑΓΜΑΤΙΚΕΣ" => "g-b4dc4e138aaf2775",
            "ΧΑΡΑΚΤΗΡΕΣ" => "g-ed91d7a67ccd862d",
            "ΛΟΓΙΚΕΣ" => "g-8b288bfd85602c50",
            _ => "g-026421c8cb1eb767",
        };
        return Some((
            format!("{ty}: {}.", localize(meaning, language)),
            localize("g-cac46f26d63d4cad", language),
            localize("g-0a9eb95e24ea2fba", language),
        ));
    }
    if hint.topic == LearningTopic::Assignment {
        return Some((
            localize("g-c81e7fd3791d3bdf", language),
            localize("g-d290e612ec7a82b4", language),
            localize("g-79645febe2c75622", language),
        ));
    }
    let name = hint.name.as_deref().unwrap_or_default();
    let (explanation, concept, experiment): (Translations, Translations, Translations) = match name
    {
        "ΠΡΟΓΡΑΜΜΑ" | "ΑΡΧΗ" | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ" | "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ" | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => {
            (
                match name {
                    "ΠΡΟΓΡΑΜΜΑ" => "g-80e69767189134b6",
                    "ΑΡΧΗ" => "g-ab55a06ef54bb466",
                    _ => "g-fe16ab8925d84755",
                },
                "g-f946d23293f63ac2",
                "g-4247d8737426689f",
            )
        }
        "ΣΤΑΘΕΡΕΣ" => (
            "g-efd72fef90592352",
            "g-503e0acf8ec6fbfc",
            "g-e312b6c1c18842f9",
        ),
        "ΜΕΤΑΒΛΗΤΕΣ" => (
            "g-14b0a2e5bce6099b",
            "g-c4269b496023e285",
            "g-5845513a2471f016",
        ),
        "ΤΕΛΟΣ_ΑΝ" => (
            "g-75dd4019a81f777c",
            "g-120e9bb7e66b8182",
            "g-832f702776ac987f",
        ),
        "ΑΛΛΙΩΣ_ΑΝ" | "ΑΛΛΙΩΣ" | "ΑΝ" => (
            "g-26aaa3ce0bd46833",
            "g-50bd8e73dfdf69b0",
            "g-5497913f96cab911",
        ),
        "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ" => (
            "g-003f7be65e5a73e6",
            "g-7acd724002b98e03",
            "g-fc1bd680c600c50a",
        ),
        "ΕΠΙΛΕΞΕ" | "ΠΕΡΙΠΤΩΣΗ" => (
            "g-6d484bac9b373ac3",
            "g-860335a957f64f8f",
            "g-1452d66530eb11e8",
        ),
        "ΟΣΟ" | "ΓΙΑ" | "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" | "ΜΕΧΡΙΣ_ΟΤΟΥ" | "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ" => {
            (
                match name {
                    "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ" => "g-ff25ada905d2e404",
                    "ΓΙΑ" => "g-e91469eb2979b58f",
                    "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" | "ΜΕΧΡΙΣ_ΟΤΟΥ" => {
                        "g-3073ca08490c485a"
                    }
                    _ => "g-85b4cf628150ea0f",
                },
                "g-6e1805701c5977e1",
                "g-79869eb4bce90eee",
            )
        }
        "ΚΑΛΕΣΕ" => (
            "g-675c9809ce82b4fe",
            "g-e79e5f701d7d2d6c",
            "g-a7dafaa9962e3ccc",
        ),
        _ if hint.topic == LearningTopic::Return => (
            "g-10941a6f2bc69cc1",
            "g-842bc20e9f005bb3",
            "g-d03695b1dfbce846",
        ),
        "ΓΡΑΨΕ" => (
            "g-fd6c41347a0c18a2",
            "g-bf155ded999caf10",
            "g-ef7812589f74cfb9",
        ),
        "ΔΙΑΒΑΣΕ" => (
            "g-e22099a2e2af0657",
            "g-4b9bcc7d37b73e43",
            "g-75ce64ad5171f17d",
        ),
        _ => return None,
    };
    Some((
        localize(explanation, language),
        localize(concept, language),
        localize(experiment, language),
    ))
}

// Add details for operations used in the selected expression.
pub(crate) fn copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    let (explanation, mut concept, mut experiment) = base_copy(hint, language)?;
    if let Some(expression) = hint.expression.as_deref() {
        for (function, meaning) in [
            ("ΗΜ", "g-105afb65451e7f84"),
            ("ΣΥΝ", "g-2fac33f6acc6c0f3"),
            ("ΕΦ", "g-55a98f38dd98d802"),
            ("Τ_Ρ", "g-b9c905085ee888ff"),
            ("ΛΟΓ", "g-c2aa5442292aa1a1"),
            ("Ε", "g-dc15a42a652ef896"),
            ("Α_Μ", "g-47af26acd1d3569d"),
            ("Α_Τ", "g-57bbd66503183355"),
        ] {
            if has_function(expression, function) {
                concept.push_str(&format!(" {function}: {}.", localize(meaning, language)));
                let (first, second) = match function {
                    "ΛΟΓ" => (1, 2),
                    "Τ_Ρ" => (4, 9),
                    _ => (0, 1),
                };
                experiment = format!(
                    "{} {function}({first}) / {function}({second}).",
                    localize("g-90bae4b612e76ced", language)
                );
            }
        }
        let masked = crate::languages::glossa::views::without_literals_and_comments(expression);
        let upper = masked.to_uppercase();
        let operators = [
            ("DIV", "g-9ceebb541b4fc8e9"),
            ("MOD", "g-101383c1e3a8dd53"),
            ("ΚΑΙ", "g-d39bb50490aa07f3"),
            ("Ή", "g-3aabdb28f4c5cca6"),
            ("ΟΧΙ", "g-0a15342ea748e58a"),
        ];
        for (operator, meaning) in operators {
            if upper
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word == operator)
            {
                concept.push(' ');
                concept.push_str(&localize(meaning, language));
            }
        }
        for (operator, meaning) in [
            ("+", "g-8e9cba3df8bcc463"),
            ("-", "g-8b334934ccf05d76"),
            ("*", "g-df282baa7d67e332"),
            ("/", "g-a8596910e32f85aa"),
            ("^", "g-d5f3c0c9033bb48f"),
        ] {
            if upper.contains(operator) {
                concept.push(' ');
                concept.push_str(&localize(meaning, language));
            }
        }
        let comparisons = [
            ("<>", "g-be4cc2d144180014"),
            ("<=", "g-f9616f369b10bff5"),
            (">=", "g-8cfbca1652050604"),
            ("=", "g-d34d6d6452b286ae"),
            ("<", "g-15ee4aa7cf50465d"),
            (">", "g-0f686efce22af1bc"),
        ];
        let mut rest = upper.as_str();
        let mut seen = std::collections::HashSet::new();
        while !rest.is_empty() {
            if let Some((operator, meaning)) =
                comparisons.iter().find(|(op, _)| rest.starts_with(op))
            {
                if seen.insert(*operator) {
                    concept.push(' ');
                    concept.push_str(&localize(*meaning, language));
                }
                rest = &rest[operator.len()..];
            } else {
                rest = &rest[rest.chars().next().unwrap().len_utf8()..];
            }
        }
        if masked.contains('[') && masked.contains(']') {
            concept.push(' ');
            concept.push_str(&localize("g-9cc1df36fe370a54", language));
        }
    }
    Some((explanation, concept, experiment))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::learning::learning_hint;
    use crate::languages::model::Language;

    #[test]
    fn explains_declarations_assignments_and_operations_in_each_locale() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, a[N]\nΑΡΧΗ\nx <- Α_Μ (ΗΜ (1)) + 5 DIV 2\nΓΡΑΨΕ a[1], Τ_Ρ (4)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        for language in [
            UiLanguage::Portuguese,
            UiLanguage::English,
            UiLanguage::Spanish,
        ] {
            for line in [3, 5, 7, 8] {
                let hint = learning_hint(source, line, Language::Glossa);
                let (explanation, concept, experiment) = copy(&hint, language).unwrap();
                assert!(!explanation.is_empty() && !concept.is_empty() && !experiment.is_empty());
                if line == 7 {
                    assert!(
                        concept.contains("Α_Μ")
                            && concept.contains("ΗΜ")
                            && concept.contains("DIV")
                            && concept.contains('+'),
                        "{concept}"
                    );
                }
                if line == 8 {
                    assert!(concept.contains("Τ_Ρ"), "{concept}");
                }
            }
        }
        assert!(!has_function("'ΗΜ (1)' ! ΗΜ(2)", "ΗΜ"));
        assert!(!has_function("OTHER_ΗΜ (1)", "ΗΜ"));
    }

    #[test]
    fn explains_selection_and_loop_terminators() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΕΠΙΛΕΞΕ 1\nΠΕΡΙΠΤΩΣΗ 1\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ\nΟΣΟ ΑΛΗΘΗΣ ΕΠΑΝΑΛΑΒΕ\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        for (line, keyword) in [(6, "ΕΠΙΛΕΞΕ"), (8, "ΟΣΟ")] {
            let hint = learning_hint(source, line, Language::Glossa);
            for language in [
                UiLanguage::Portuguese,
                UiLanguage::English,
                UiLanguage::Spanish,
            ] {
                assert!(copy(&hint, language).unwrap().0.contains(keyword));
            }
        }
    }

    #[test]
    fn displays_array_bounds_parameter_types_and_return_type() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: m[N, 2]\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(x): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x[3]\nΑΡΧΗ\nF <- x[1]\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
        let matrix = learning_hint(source, 5, Language::Glossa);
        let rendered = crate::features::learning::format_learning_symbol(
            &matrix.variables[0],
            Language::Glossa,
            UiLanguage::Portuguese,
            false,
        );
        assert!(rendered.contains("[1 até 3, 1 até 2]"), "{rendered}");
        let function = learning_hint(source, 8, Language::Glossa);
        let rendered = copy(&function, UiLanguage::Portuguese).unwrap().0;
        assert!(
            rendered.contains("ΑΚΕΡΑΙΕΣ")
                && rendered.contains("1 até 3")
                && rendered.contains("ΑΚΕΡΑΙΑ"),
            "{rendered}"
        );
    }

    #[test]
    fn explanations_cover_branches_and_function_results_in_each_locale() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΑΝ 1 = 1 ΤΟΤΕ\nΑΛΛΙΩΣ_ΑΝ 1 = 2 ΤΟΤΕ\nΑΛΛΙΩΣ\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(): ΑΚΕΡΑΙΑ\nΑΡΧΗ\nF <- 1\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
        for line in [3, 4, 5, 6, 8, 10] {
            let hint = learning_hint(source, line, Language::Glossa);
            let pt = copy(&hint, UiLanguage::Portuguese)
                .unwrap_or_else(|| panic!("line {line}: {hint:?}"));
            let en = copy(&hint, UiLanguage::English).unwrap();
            let es = copy(&hint, UiLanguage::Spanish).unwrap();
            assert!(
                !pt.0.is_empty() && pt.0 != en.0 && en.0 != es.0,
                "line {line}"
            );
        }
    }
}
