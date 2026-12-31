use std::path::Path;

fn check_directory(path: &Path, violations: &mut Vec<String>) {
    for entry in std::fs::read_dir(path).expect("read source directory") {
        let path = entry.expect("read source entry").path();
        if path.is_dir() {
            check_directory(&path, violations);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let name = path.file_name().unwrap().to_string_lossy();
            if name.contains("tests") || name.contains("conformance") {
                continue;
            }
            let source = std::fs::read_to_string(&path).expect("read source");
            // Test modules may explicitly exercise concrete integrations.
            let production = source.split("#[cfg(test)]").next().unwrap_or_default();
            for (line, text) in production.lines().enumerate() {
                let concrete = [
                    "languages::portugol::",
                    "languages::potigol::",
                    "languages::glossa::",
                    "languages::calango::",
                    "languages::pseint::",
                    "languages::sl::",
                    "languages::ap_csp::",
                    "languages::cambridge::",
                    "languages::algobox::",
                    "languages::lse::",
                ];
                if concrete.iter().any(|prefix| text.contains(prefix)) {
                    violations.push(format!(
                        "{}:{}: direct integration reference",
                        path.display(),
                        line + 1
                    ));
                }
                let specific = [
                    "Language::Portugol",
                    "Language::Visualg",
                    "Language::Potigol",
                    "Language::GPortugol",
                    "Language::Calango",
                    "Language::Mapler",
                    "Language::PseInt",
                    "Language::Sl",
                    "Language::ApCsp",
                    "Language::Glossa",
                    "Language::Cambridge",
                    "Language::AlgoBox",
                    "Language::Lse",
                ];
                if (text.contains("==")
                    || text.contains("!=")
                    || text.contains("match ")
                    || text.contains("=>")
                    || text.contains("matches!"))
                    && specific.iter().any(|name| text.contains(name))
                {
                    violations.push(format!(
                        "{}:{}: language-specific condition",
                        path.display(),
                        line + 1
                    ));
                }
            }
        }
    }
}

#[test]
fn shared_code_does_not_depend_on_concrete_integrations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut violations = Vec::new();
    for directory in ["app", "features", "ui", "localization"] {
        check_directory(&root.join(directory), &mut violations);
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn language_adapters_do_not_add_source_rewriting_debuggers() {
    fn inspect(path: &Path, violations: &mut Vec<String>) {
        for entry in std::fs::read_dir(path).expect("read language directory") {
            let path = entry.expect("read language entry").path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == "debug_vm") {
                    violations.push(path.display().to_string());
                } else {
                    inspect(&path, violations);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                if path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().contains("tests"))
                {
                    continue;
                }
                let source = std::fs::read_to_string(&path).expect("read language source");
                let production = source.split("#[cfg(test)]").next().unwrap_or_default();
                for (line, text) in production.lines().enumerate() {
                    if text.contains("Trace::instrument(")
                        || text.contains("Trace::instrument_with_")
                        || text.contains("checkpoints::instrument")
                        || text.contains(".instrument(")
                    {
                        violations.push(format!("{}:{}", path.display(), line + 1));
                    }
                }
            }
        }
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/languages");
    let mut violations = Vec::new();
    inspect(&root, &mut violations);
    assert!(
        violations.is_empty(),
        "Use interpreter debug callbacks: {}",
        violations.join(", ")
    );
}

#[test]
fn language_adapters_do_not_add_language_engines() {
    fn inspect(path: &Path, root: &Path, violations: &mut Vec<String>) {
        for entry in std::fs::read_dir(path).expect("read language directory") {
            let path = entry.expect("read language entry").path();
            if path.is_dir() {
                inspect(&path, root, violations);
                continue;
            }
            if !path.extension().is_some_and(|extension| extension == "rs")
                || path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().contains("tests"))
            {
                continue;
            }
            let relative = path.strip_prefix(root).expect("language source path");
            let name = path.file_name().unwrap().to_string_lossy();
            if ["semantic.rs", "parser.rs", "interpreter.rs", "evaluator.rs"]
                .contains(&name.as_ref())
            {
                violations.push(relative.display().to_string());
            }
            let source = std::fs::read_to_string(&path).expect("read language source");
            let production = source.split("#[cfg(test)]").next().unwrap_or_default();
            for (line, text) in production.lines().enumerate() {
                if [
                    "struct Parser",
                    "struct Interpreter",
                    "struct Machine",
                    "enum Expression",
                    "enum Statement",
                    "fn parse_expression",
                    "fn parse_statement",
                    "fn eval_expression",
                ]
                .iter()
                .any(|signature| text.contains(signature))
                {
                    violations.push(format!("{}:{}", relative.display(), line + 1));
                }
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/languages");
    let mut violations = Vec::new();
    inspect(&root, &root, &mut violations);
    assert!(
        violations.is_empty(),
        "Use the interpreter API: {}",
        violations.join(", ")
    );
}
