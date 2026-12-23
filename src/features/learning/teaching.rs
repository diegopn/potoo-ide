use crate::localization::UiLanguage;

use super::LearningHint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DimensionStyle {
    Default,
    Inclusive,
    Count,
    OneBased,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AssignmentSyntax {
    Operator,
    Arrow,
    Lse,
    AlgoBox,
}

#[derive(Debug)]
pub(crate) struct TeachingRules {
    pub(crate) assignment_syntax: AssignmentSyntax,
    pub(crate) prefix_expression: bool,
    pub(crate) prepare_statement: Option<fn(&str, usize, &str) -> Option<String>>,
    pub(crate) condition: Option<fn(&str) -> String>,
    pub(crate) loop_condition: Option<fn(&str) -> Option<String>>,
    pub(crate) return_assignment: bool,
    pub(crate) check_constants: bool,
    pub(crate) assignment_operator: &'static str,
    pub(crate) output_line_break: fn(&LearningHint) -> Option<bool>,
    pub(crate) input_description: fn(&str) -> Option<&'static str>,
    pub(crate) implicit_void: bool,
    pub(crate) plain_input_call: bool,
    pub(crate) module_calls: bool,
    pub(crate) dimensions: DimensionStyle,
    pub(crate) specialized_copy:
        Option<fn(&LearningHint, UiLanguage) -> Option<(String, String, String)>>,
    pub(crate) loop_copy: fn(&LearningHint) -> Option<[&'static str; 3]>,
}

impl TeachingRules {
    pub(crate) const DEFAULT: Self = Self {
        assignment_syntax: AssignmentSyntax::Operator,
        prefix_expression: false,
        prepare_statement: None,
        condition: None,
        loop_condition: None,
        return_assignment: false,
        check_constants: true,
        assignment_operator: "=",
        output_line_break: |_| None,
        input_description: |_| None,
        implicit_void: false,
        plain_input_call: false,
        module_calls: false,
        dimensions: DimensionStyle::Default,
        specialized_copy: None,
        loop_copy: |_| None,
    };
}
