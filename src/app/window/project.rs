use super::*;

pub(super) fn new_source_path(
    root: &Path,
    name: &str,
    default_language: Language,
    ui_language: UiLanguage,
) -> Result<(PathBuf, Language), String> {
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.ends_with('.')
        || name.contains('/')
        || name.contains('\\')
        || is_reserved_windows_file_name(name)
        || name
            .chars()
            .any(|character| character.is_control() || "<>:\"|?*".contains(character))
    {
        return Err(tr(
            ui_language,
            "Use um nome simples, sem pastas ou caracteres especiais.",
        )
        .to_string());
    }

    let requested_path = Path::new(name);
    let language = match requested_path.extension() {
        Some(_) => Language::from_path(requested_path).ok_or_else(|| {
            tr(ui_language, "Use a extensão de uma linguagem suportada.").to_string()
        })?,
        None => default_language,
    };
    let file_name = if requested_path.extension().is_some() {
        name.to_string()
    } else {
        format!("{name}.{}", language.extension())
    };
    Ok((root.join(file_name), language))
}

pub(super) fn resolve_project_directory(
    root: &Path,
    relative_directory: &Path,
    ui_language: UiLanguage,
) -> Result<PathBuf, String> {
    if relative_directory
        .components()
        .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(tr(ui_language, "A pasta selecionada não está disponível.").to_string());
    }

    let project_root = fs::canonicalize(root)
        .map_err(|_| tr(ui_language, "A pasta selecionada não está disponível.").to_string())?;
    let directory = fs::canonicalize(project_root.join(relative_directory))
        .map_err(|_| tr(ui_language, "A pasta selecionada não está disponível.").to_string())?;
    if directory.is_dir() && directory.starts_with(&project_root) {
        Ok(directory)
    } else {
        Err(tr(ui_language, "A pasta selecionada não está disponível.").to_string())
    }
}

pub(super) fn is_reserved_windows_file_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|number| {
            matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        })
    })
}

pub(super) fn is_valid_directory_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !is_reserved_windows_file_name(name)
        && !name
            .chars()
            .any(|character| character.is_control() || "<>:\"|?*".contains(character))
}

pub(super) fn normalized_project_item_name(
    path: &Path,
    name: &str,
    is_directory: bool,
    ui_language: UiLanguage,
) -> Result<String, String> {
    let name = name.trim();
    if !is_valid_directory_name(name) {
        return Err(tr(
            ui_language,
            "Use um nome simples, sem pastas ou caracteres especiais.",
        )
        .to_string());
    }

    if !is_directory && let Some(language) = Language::from_path(path) {
        let requested_path = Path::new(name);
        return match requested_path.extension() {
            None => Ok(format!("{name}.{}", language.extension())),
            Some(_) if Language::from_path(requested_path).is_some() => Ok(name.to_string()),
            Some(_) => {
                Err(tr(ui_language, "Use a extensão de uma linguagem suportada.").to_string())
            }
        };
    }

    Ok(name.to_string())
}

pub(super) fn supported_save_path(
    path: PathBuf,
    default_language: Language,
    ui_language: UiLanguage,
) -> Result<(PathBuf, Language), String> {
    if let Some(save_path) = crate::languages::integration::for_language(default_language).save_path
        && let Some(path) = save_path(&path)
    {
        return Ok((path, default_language));
    }
    match path.extension() {
        Some(_) => Language::from_path(&path)
            .map(|language| (path, language))
            .ok_or_else(|| {
                tr(
                    ui_language,
                    "Salve o código com a extensão de uma linguagem suportada.",
                )
                .to_string()
            }),
        None => Ok((
            path.with_extension(default_language.extension()),
            default_language,
        )),
    }
}

pub(super) fn scan_project_files(
    root: &Path,
    cancelled: &dyn Fn() -> bool,
) -> std::io::Result<Vec<ProjectFile>> {
    struct ScannedChild {
        path: PathBuf,
        is_directory: bool,
        sort_name: String,
    }

    let check_cancelled = || {
        if cancelled() {
            Err(std::io::Error::from(std::io::ErrorKind::Interrupted))
        } else {
            Ok(())
        }
    };
    let children = |directory: &Path| -> std::io::Result<Vec<ScannedChild>> {
        check_cancelled()?;
        let mut children = Vec::new();
        for entry in fs::read_dir(directory)? {
            check_cancelled()?;
            let entry = entry?;
            let file_type = entry.file_type()?;
            let visible_name = entry.file_name().to_string_lossy().into_owned();
            if visible_name.starts_with('.')
                || matches!(visible_name.as_str(), "target" | "node_modules")
                || !(file_type.is_dir() || file_type.is_file())
            {
                continue;
            }
            children.push(ScannedChild {
                path: entry.path(),
                is_directory: file_type.is_dir(),
                sort_name: visible_name.to_lowercase(),
            });
        }
        children.sort_by(|left, right| {
            right
                .is_directory
                .cmp(&left.is_directory)
                .then_with(|| left.sort_name.cmp(&right.sort_name))
        });
        children.reverse();
        Ok(children)
    };

    let mut entries = Vec::new();
    let mut pending = children(root)?;
    while let Some(child) = pending.pop() {
        check_cancelled()?;
        if child.is_directory {
            pending.extend(children(&child.path)?);
        }
        entries.push(ProjectFile {
            relative_path: child
                .path
                .strip_prefix(root)
                .unwrap_or(&child.path)
                .to_string_lossy()
                .into_owned(),
            path: child.path,
            is_directory: child.is_directory,
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod scan_tests {
    use super::*;
    use std::cell::Cell;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Directory(PathBuf);

    impl Directory {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("potoo-project-scan-{}-{nonce}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn scan_keeps_depth_first_order_and_skips_generated_directories() {
        let root = Directory::new();
        for directory in ["Alpha/nested", "target", ".hidden"] {
            fs::create_dir_all(root.0.join(directory)).unwrap();
        }
        for file in [
            "Alpha/nested/a.por",
            "Alpha/z.por",
            "b.por",
            "target/ignored",
        ] {
            fs::write(root.0.join(file), "").unwrap();
        }
        let entries = scan_project_files(&root.0, &|| false).unwrap();
        let paths: Vec<_> = entries
            .iter()
            .map(|entry| entry.path.strip_prefix(&root.0).unwrap())
            .collect();
        let expected: Vec<_> = [
            "Alpha",
            "Alpha/nested",
            "Alpha/nested/a.por",
            "Alpha/z.por",
            "b.por",
        ]
        .into_iter()
        .map(Path::new)
        .collect();
        assert_eq!(paths, expected);
    }

    #[test]
    fn scan_stops_when_a_new_request_supersedes_it() {
        let root = Directory::new();
        for index in 0..20 {
            fs::write(root.0.join(format!("{index}.por")), "").unwrap();
        }
        let checks = Cell::new(0);
        let error = scan_project_files(&root.0, &|| {
            checks.set(checks.get() + 1);
            checks.get() >= 5
        })
        .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
    }
}
