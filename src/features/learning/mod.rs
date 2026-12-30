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
pub(crate) use teaching::{DimensionStyle, TeachingRules};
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
pub(crate) use model::*;

use self::context::nonempty_list;
use self::facts::{learning_facts, unrecognized_facts};
use self::problems::*;
use crate::features::execution::ExecutionDiagnostic;
use crate::languages::model::Language;

pub(crate) fn is_available(language: Language) -> bool {
    language.profile().learning.is_some()
}
