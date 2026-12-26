use crate::features::learning::{DimensionStyle, TeachingRules};

pub(crate) static RULES: TeachingRules = TeachingRules {
    syntax: crate::features::learning::TeachingSyntax {
        true_literals: &["verdadero"],
        false_literals: &["falso"],
        declaration_prefixes: &[],
        condition_starts: &["si "],
        condition_ends: &[" entonces"],
        loop_starts: &["mientras"],
        repeat_starts: &["repetir"],
        repeat_ends: &["hasta"],
        loop_ends: &[" hacer", " {"],
        return_starts: &["retorna"],
    },
    assignment_operator: "=",
    dimensions: DimensionStyle::OneBased,
    ..TeachingRules::DEFAULT
};
