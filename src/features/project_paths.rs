use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy)]
pub(crate) enum PathPolicy {
    Data,
    ExistingFile,
    OptionalFile,
    OutputFile,
}

#[derive(Debug)]
pub(crate) enum PathError {
    NoRoot,
    Invalid,
    Outside,
    Missing,
    Io(std::io::Error),
}

/// Resolve each existing component before appending any missing components.
pub(crate) fn resolve(
    root: Option<&Path>,
    relative: &str,
    policy: PathPolicy,
) -> Result<Option<PathBuf>, PathError> {
    let root = fs::canonicalize(root.ok_or(PathError::NoRoot)?).map_err(PathError::Io)?;
    let relative = Path::new(relative);
    if relative.is_absolute()
        || relative.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(PathError::Outside);
    }
    let parts: Vec<_> = relative
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    if parts.is_empty() && !matches!(policy, PathPolicy::Data) {
        return Err(PathError::Invalid);
    }
    let mut path = root.clone();
    for (index, part) in parts.iter().enumerate() {
        let last = index + 1 == parts.len();
        let candidate = path.join(part);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) => {
                if last
                    && matches!(policy, PathPolicy::OutputFile)
                    && metadata.file_type().is_symlink()
                {
                    return Err(PathError::Invalid);
                }
                path = fs::canonicalize(candidate).map_err(PathError::Io)?;
                if !path.starts_with(&root) {
                    return Err(PathError::Outside);
                }
                if !last && !path.is_dir() {
                    return Err(PathError::Invalid);
                }
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return match policy {
                    PathPolicy::ExistingFile => Err(PathError::Missing),
                    PathPolicy::OptionalFile => Ok(None),
                    PathPolicy::OutputFile if !last => Err(PathError::Missing),
                    PathPolicy::Data | PathPolicy::OutputFile => {
                        path.push(part);
                        for remaining in &parts[index + 1..] {
                            path.push(remaining);
                        }
                        Ok(Some(path))
                    }
                };
            }
            Err(error) => return Err(PathError::Io(error)),
        }
    }
    if !matches!(policy, PathPolicy::Data) && !path.is_file() {
        return Err(PathError::Invalid);
    }
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_traversal_and_dangling_links() {
        let root = std::env::temp_dir().join(format!("potoo-path-test-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert!(resolve(Some(&root), "../outside", PathPolicy::Data).is_err());
        #[cfg(unix)]
        {
            let link = root.join("dangling");
            let _ = fs::remove_file(&link);
            std::os::unix::fs::symlink(root.join("../missing-outside"), &link).unwrap();
            assert!(resolve(Some(&root), "dangling", PathPolicy::Data).is_err());
            fs::remove_file(link).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }
}

pub(crate) fn normalize_file_selection_suffixes(suffixes: &str) -> Option<Vec<String>> {
    let mut normalized = Vec::new();
    for suffix in suffixes.split(',') {
        let suffix = suffix.trim();
        if matches!(suffix, "*" | "*.*") {
            return None;
        }
        let suffix = suffix.trim_start_matches('*').trim_start_matches('.');
        if !suffix.is_empty() {
            normalized.push(suffix.to_owned());
        }
    }
    Some(normalized)
}
