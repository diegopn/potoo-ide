use crate::features::learning::{DimensionStyle, TeachingRules};

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: potoo_ap_csp_pseudocode_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::Default,
    ..TeachingRules::DEFAULT
};
