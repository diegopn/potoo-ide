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

    pub(crate) fn profile(self) -> &'static ProjectTemplateProfile {
        let profile = match self {
            Self::GPortugol => &TEMPLATES[0],
            Self::Visualg => &TEMPLATES[1],
            Self::Portugol20 => &TEMPLATES[2],
            Self::Mapler => &TEMPLATES[3],
            Self::PotigolClassic => &TEMPLATES[4],
            Self::PotigolJerimum => &TEMPLATES[5],
            Self::Calango => &TEMPLATES[6],
            Self::PseInt => &TEMPLATES[7],
            Self::Sl => &TEMPLATES[8],
            Self::ApCsp => &TEMPLATES[9],
            Self::Glossa => &TEMPLATES[10],
            Self::Cambridge => &TEMPLATES[11],
            Self::AlgoBox => &TEMPLATES[12],
            Self::Lse => &TEMPLATES[13],
        };
        debug_assert_eq!(profile.template, self);
        profile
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
    pub(crate) template: ProjectTemplate,
    pub(crate) language: Language,
    pub(crate) sample: &'static str,
    pub(crate) new_file_sample: &'static str,
    pub(crate) group: ProjectTemplateGroup,
}

static TEMPLATES: [ProjectTemplateProfile; 14] = [
    ProjectTemplateProfile {
        template: ProjectTemplate::GPortugol,
        language: Language::GPortugol,
        sample: crate::languages::portugol::g_portugol::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Portugol,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Visualg,
        language: Language::Visualg,
        sample: crate::languages::portugol::visualg::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Portugol,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Portugol20,
        language: Language::Portugol,
        sample: crate::languages::portugol::studio_20::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Portugol,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Mapler,
        language: Language::Mapler,
        sample: crate::languages::portugol::mapler::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Portugol,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::PotigolClassic,
        language: Language::Potigol,
        sample: crate::languages::potigol::classic::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Potigol,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::PotigolJerimum,
        language: Language::Potigol,
        sample: crate::languages::potigol::jerimum::examples::SAMPLE,
        new_file_sample: crate::languages::potigol::jerimum::examples::SAMPLE,
        group: ProjectTemplateGroup::Potigol,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Calango,
        language: Language::Calango,
        sample: crate::languages::calango::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Calango,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::PseInt,
        language: Language::PseInt,
        sample: crate::languages::pseint::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::PseInt,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Sl,
        language: Language::Sl,
        sample: crate::languages::sl::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Sl,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::ApCsp,
        language: Language::ApCsp,
        sample: crate::languages::ap_csp::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::ApCsp,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Glossa,
        language: Language::Glossa,
        sample: crate::languages::glossa::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Glossa,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Cambridge,
        language: Language::Cambridge,
        sample: crate::languages::cambridge::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Cambridge,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::AlgoBox,
        language: Language::AlgoBox,
        sample: crate::languages::algobox::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::AlgoBox,
    },
    ProjectTemplateProfile {
        template: ProjectTemplate::Lse,
        language: Language::Lse,
        sample: crate::languages::lse::examples::SAMPLE,
        new_file_sample: "",
        group: ProjectTemplateGroup::Lse,
    },
];
