use crate::features::learning::{DimensionStyle, TeachingRules};

pub(crate) static RULES: TeachingRules = TeachingRules {
    assignment_operator: potoo_sl_interpreter::ASSIGNMENT_OPERATOR,
    dimensions: DimensionStyle::OneBased,
    ..TeachingRules::DEFAULT
};
