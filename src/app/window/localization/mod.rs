mod theme;

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) use tests::{UI_TRANSLATION_KEYS, translate_known_text};
pub(super) use theme::theme_is_dark;

use super::*;

pub(crate) use crate::localization::UiLanguage;

impl UiLanguage {
    pub(super) fn from_system() -> Self {
        Self::from_language_names(gtk::glib::language_names())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThemePreference {
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub(super) fn selected_index(self) -> u32 {
        match self {
            Self::System => 0,
            Self::Light => 1,
            Self::Dark => 2,
        }
    }

    pub(super) fn from_selected_index(index: u32) -> Self {
        match index {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub(super) fn from_key(key: &str) -> Self {
        match key {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
}

pub(crate) fn tr(language: UiLanguage, portuguese: &'static str) -> &'static str {
    crate::localization::interface_text(language.key(), portuguese)
        .unwrap_or("Translation unavailable.")
}
