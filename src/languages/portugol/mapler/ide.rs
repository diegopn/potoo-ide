use crate::languages::integration::{DEFAULT, Integration, LegacyOpen};
use std::path::{Path, PathBuf};

fn is_text(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
}

fn save_path(path: &Path) -> Option<PathBuf> {
    is_text(path).then(|| path.with_extension("mapler"))
}

fn protect_existing_save(source: &Path, destination: &Path) -> bool {
    source != destination && is_text(source) && destination.exists()
}

fn suggested_name(path: &Path) -> Option<String> {
    save_path(path)?
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

static LEGACY_OPEN: LegacyOpen = LegacyOpen {
    extension: "txt",
    title: "Abrir arquivo Mapler",
    question: "Deseja abrir este arquivo .txt como Mapler?",
    detail: "A IDE original do Mapler usa .txt. O Potoo usa .mapler; arquivos .txt só são abertos como Mapler após esta confirmação.",
    action: "Abrir como Mapler",
};

pub(crate) static INTEGRATION: Integration = Integration {
    save_path: Some(save_path),
    protect_existing_save: Some(protect_existing_save),
    suggested_name: Some(suggested_name),
    legacy_open: Some(&LEGACY_OPEN),
    ..DEFAULT
};
