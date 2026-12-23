mod analysis;
pub(crate) mod catalog;
pub(crate) mod context;
mod diagnostics;
mod facts;
mod model;
mod presentation;
mod problem_presentation;
pub(crate) use problem_presentation::{
    localize_learning_problem, translate_interpreter_diagnostic,
};
mod teaching;
pub(crate) use teaching::{AssignmentSyntax, DimensionStyle, TeachingRules, TeachingSyntax};
mod problems;
pub(crate) use presentation::format_learning_symbol;
pub(crate) use presentation::learning_copy;

#[cfg(test)]
mod tests;

pub(crate) use crate::languages::model::{
    SourceCall, SourceConstruct, SourceLineAnalysis, SourceLineAnalysisOutcome, SourceSymbol,
};
pub(crate) use analysis::learning_hint_with_adapter;
#[cfg(test)]
pub(crate) use analysis::{learning_hint, learning_hint_with_runtime};
pub(crate) use context::assignment_operator;
pub(crate) use facts::source_call;
pub(crate) use model::*;

use self::context::{expression_for_line, input_target, loop_condition};
use self::facts::{call_from_source, learning_facts, unrecognized_facts};
use self::problems::*;
use crate::features::execution::ExecutionDiagnostic;
use crate::features::source::{read_identifier, read_integer, skip_spaces};
use crate::languages::model::{Language, SourceDimension};

use std::collections::HashMap;

pub(crate) fn is_available(language: Language) -> bool {
    language.profile().learning.is_some()
}
