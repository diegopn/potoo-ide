use crate::features::learning::{DimensionStyle, TeachingRules};

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: potoo_pseint_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::Count,
    ..TeachingRules::DEFAULT
};
