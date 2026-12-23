use super::*;

pub(super) fn safe_project_file(root: Option<&Path>, relative: &str) -> Result<PathBuf, String> {
    safe_project_path(root, relative, false)?
        .ok_or_else(|| "arquivo do projeto indisponível".to_owned())
}

pub(super) fn safe_project_image_file(
    root: Option<&Path>,
    relative: &str,
) -> Result<Option<PathBuf>, String> {
    safe_project_path(root, relative, true)
}

pub(super) fn safe_project_path(
    root: Option<&Path>,
    relative: &str,
    allow_missing_file: bool,
) -> Result<Option<PathBuf>, String> {
    use crate::features::project_paths::{PathError, PathPolicy, resolve};
    let policy = if allow_missing_file {
        PathPolicy::OptionalFile
    } else {
        PathPolicy::ExistingFile
    };
    resolve(root, relative, policy).map_err(|error| match error {
        PathError::NoRoot => "abra um projeto para carregar recursos gráficos".to_owned(),
        PathError::Io(error) => format!("arquivo do projeto indisponível: {error}"),
        _ => "o caminho deve apontar para um arquivo do projeto".to_owned(),
    })
}

pub(super) fn safe_project_output(root: Option<&Path>, relative: &str) -> Result<PathBuf, String> {
    use crate::features::project_paths::{PathError, PathPolicy, resolve};
    resolve(root, relative, PathPolicy::OutputFile)
        .map(|path| path.expect("output path is returned even when missing"))
        .map_err(|error| match error {
            PathError::NoRoot => "abra um projeto para salvar imagens".to_owned(),
            PathError::Io(error) => format!("arquivo de destino inválido: {error}"),
            _ => "o caminho do arquivo é inválido".to_owned(),
        })
}
