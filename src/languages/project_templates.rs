use crate::languages::model::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectTemplate {
    Portugol20,
    GPortugol,
    Visualg,
    PotigolClassic,
    PotigolJerimum,
    Calango,
    Mapler,
    PseInt,
    Sl,
    ApCsp,
    Glossa,
    Cambridge,
    AlgoBox,
    Lse,
}

impl ProjectTemplate {
    pub(crate) const ALL: [Self; 14] = [
        Self::GPortugol,
        Self::Visualg,
        Self::Portugol20,
        Self::Mapler,
        Self::PotigolClassic,
        Self::PotigolJerimum,
        Self::Calango,
        Self::PseInt,
        Self::Sl,
        Self::ApCsp,
        Self::Glossa,
        Self::Cambridge,
        Self::AlgoBox,
        Self::Lse,
    ];

    pub(crate) fn profile(self) -> ProjectTemplateProfile {
        let (language, group) = match self {
            Self::GPortugol => (Language::GPortugol, ProjectTemplateGroup::Portugol),
            Self::Visualg => (Language::Visualg, ProjectTemplateGroup::Portugol),
            Self::Portugol20 => (Language::Portugol, ProjectTemplateGroup::Portugol),
            Self::Mapler => (Language::Mapler, ProjectTemplateGroup::Portugol),
            Self::PotigolClassic => (Language::Potigol, ProjectTemplateGroup::Potigol),
            Self::PotigolJerimum => (Language::Potigol, ProjectTemplateGroup::Potigol),
            Self::Calango => (Language::Calango, ProjectTemplateGroup::Calango),
            Self::PseInt => (Language::PseInt, ProjectTemplateGroup::PseInt),
            Self::Sl => (Language::Sl, ProjectTemplateGroup::Sl),
            Self::ApCsp => (Language::ApCsp, ProjectTemplateGroup::ApCsp),
            Self::Glossa => (Language::Glossa, ProjectTemplateGroup::Glossa),
            Self::Cambridge => (Language::Cambridge, ProjectTemplateGroup::Cambridge),
            Self::AlgoBox => (Language::AlgoBox, ProjectTemplateGroup::AlgoBox),
            Self::Lse => (Language::Lse, ProjectTemplateGroup::Lse),
        };
        let name = match self {
            Self::Mapler => "Mapler",
            Self::Cambridge => "Cambridge",
            Self::PotigolClassic => "Potigol Clássico",
            Self::PotigolJerimum => "Potigol Jerimum (Jogo 2D)",
            _ => language.label(),
        };
        let (sample, new_file_sample) = if self == Self::PotigolJerimum {
            let starter = super::potigol::jerimum::examples::SAMPLE;
            (starter, starter)
        } else {
            (language.sample(), "")
        };
        ProjectTemplateProfile {
            language,
            group,
            name,
            sample,
            new_file_sample,
        }
    }

    pub(crate) fn selector_label(self) -> String {
        let profile = self.profile();
        if profile.group == ProjectTemplateGroup::Potigol {
            profile.name.to_owned()
        } else {
            format!("{} (.{})", profile.name, profile.language.extension())
        }
    }

    pub(crate) fn default_for_language(language: Language) -> Self {
        language.profile().default_template
    }

    pub(crate) fn language(self) -> Language {
        self.profile().language
    }

    pub(crate) fn group(self) -> ProjectTemplateGroup {
        self.profile().group
    }

    pub(crate) fn file_name(self) -> &'static str {
        self.language().file_name()
    }

    pub(crate) fn sample(self) -> &'static str {
        self.profile().sample
    }

    pub(crate) fn new_file_sample(self) -> &'static str {
        self.profile().new_file_sample
    }

    pub(crate) fn in_group(group: ProjectTemplateGroup) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|template| template.group() == group)
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn for_group_order(group: ProjectTemplateGroup, order: u32) -> Option<Self> {
        if group == ProjectTemplateGroup::Calango {
            return None;
        }
        Self::in_group(group).into_iter().nth(order as usize)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectTemplateGroup {
    Portugol,
    PseInt,
    Sl,
    ApCsp,
    Potigol,
    Calango,
    Glossa,
    Cambridge,
    AlgoBox,
    Lse,
}

impl ProjectTemplateGroup {
    pub(crate) const ALL: [Self; 10] = [
        Self::Portugol,
        Self::PseInt,
        Self::Sl,
        Self::ApCsp,
        Self::Calango,
        Self::Potigol,
        Self::Glossa,
        Self::Cambridge,
        Self::AlgoBox,
        Self::Lse,
    ];

    #[cfg(test)]
    pub(crate) fn for_language(language: Language) -> Self {
        language.profile().default_template.group()
    }

    pub(crate) fn display_name(self) -> &'static str {
        match self {
            Self::Portugol => "Portugol",
            Self::PseInt => "PSeInt",
            Self::Sl => "SL (SLE)",
            Self::ApCsp => "AP CSP",
            Self::Calango => "Calango",
            Self::Potigol => "Potigol",
            Self::Glossa => "Glossa",
            Self::Cambridge => "Cambridge",
            Self::AlgoBox => "AlgoBox",
            Self::Lse => "LSE",
        }
    }

    pub(crate) fn category(self) -> ProjectTemplateCategory {
        match self {
            Self::Portugol
            | Self::PseInt
            | Self::ApCsp
            | Self::Calango
            | Self::Glossa
            | Self::Cambridge
            | Self::AlgoBox
            | Self::Lse => ProjectTemplateCategory::Pseudolanguage,
            Self::Sl | Self::Potigol => ProjectTemplateCategory::EducationalLanguage,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProjectTemplateCategory {
    Pseudolanguage,
    EducationalLanguage,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProjectTemplateProfile {
    pub(crate) name: &'static str,
    pub(crate) language: Language,
    pub(crate) sample: &'static str,
    pub(crate) new_file_sample: &'static str,
    pub(crate) group: ProjectTemplateGroup,
}
