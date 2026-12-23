use crate::features::learning::{DimensionStyle, TeachingRules};

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: "←",
    dimensions: DimensionStyle::Default,
    ..TeachingRules::DEFAULT
};
