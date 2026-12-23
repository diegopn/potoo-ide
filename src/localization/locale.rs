#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UiLanguage {
    Portuguese,
    English,
    Spanish,
    French,
    Russian,
    Arabic,
    German,
    Greek,
}

impl UiLanguage {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 8] = [
        Self::Portuguese,
        Self::English,
        Self::Spanish,
        Self::French,
        Self::Russian,
        Self::Arabic,
        Self::German,
        Self::Greek,
    ];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Portuguese => "pt-BR",
            Self::English => "en",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::Russian => "ru",
            Self::Arabic => "ar",
            Self::German => "de",
            Self::Greek => "el",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        match key {
            "pt" | "pt-BR" => Some(Self::Portuguese),
            "en" => Some(Self::English),
            "es" => Some(Self::Spanish),
            "fr" => Some(Self::French),
            "ru" => Some(Self::Russian),
            "ar" => Some(Self::Arabic),
            "de" => Some(Self::German),
            "el" => Some(Self::Greek),
            _ => None,
        }
    }

    pub(crate) fn from_locale_name(locale: &str) -> Option<Self> {
        let language = locale
            .split(['_', '-', '.', '@'])
            .next()?
            .to_ascii_lowercase();
        match language.as_str() {
            "pt" => Some(Self::Portuguese),
            "en" => Some(Self::English),
            "es" => Some(Self::Spanish),
            "fr" => Some(Self::French),
            "ru" => Some(Self::Russian),
            "ar" => Some(Self::Arabic),
            "de" => Some(Self::German),
            "el" => Some(Self::Greek),
            _ => None,
        }
    }

    pub(crate) fn from_language_names<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        names
            .into_iter()
            .find_map(|name| Self::from_locale_name(name.as_ref()))
            .unwrap_or(Self::English)
    }

    pub(crate) fn from_preference<I, S>(saved: Option<&str>, system_languages: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        saved
            .and_then(Self::from_key)
            .unwrap_or_else(|| Self::from_language_names(system_languages))
    }

    pub(crate) fn selected_index(self) -> u32 {
        match self {
            Self::Portuguese => 0,
            Self::English => 1,
            Self::Spanish => 2,
            Self::French => 3,
            Self::Russian => 4,
            Self::Arabic => 5,
            Self::German => 6,
            Self::Greek => 7,
        }
    }

    pub(crate) fn from_selected_index(index: u32) -> Self {
        match index {
            1 => Self::English,
            2 => Self::Spanish,
            3 => Self::French,
            4 => Self::Russian,
            5 => Self::Arabic,
            6 => Self::German,
            7 => Self::Greek,
            _ => Self::Portuguese,
        }
    }
}
