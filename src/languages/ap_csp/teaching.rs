use crate::features::learning::{DimensionStyle, TeachingRules};

pub(crate) static RULES: TeachingRules = TeachingRules {
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &["true"],
        false_literals: &["false"],
        declaration_prefixes: &[],
        condition_starts: &["if "],
        condition_ends: &[],
        loop_starts: &["repeat"],
        repeat_starts: &[],
        repeat_ends: &[],
        loop_ends: &[" {"],
        return_starts: &["return"],
    },
    assignment_operator: "←",
    dimensions: DimensionStyle::Default,
    ..TeachingRules::DEFAULT
};
