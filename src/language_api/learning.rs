use super::SourceDiagnostic;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceConstruct {
    Program,
    Function,
    Procedure,
    VariableDeclaration,
    Assignment,
    Call,
    MethodCall,
    Import,
    Input,
    Output,
    Decision,
    Loop,
    Return,
    Unrecognized,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceCall {
    pub(crate) receiver: Option<String>,
    pub(crate) member: String,
    pub(crate) arguments: Vec<String>,
    pub(crate) library: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SourceDimension {
    pub(crate) lower_bound: Option<i64>,
    pub(crate) upper_bound: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSymbol {
    pub(crate) name: String,
    pub(crate) type_name: String,
    pub(crate) is_constant: bool,
    pub(crate) by_reference: bool,
    pub(crate) dimensions: Vec<SourceDimension>,
    pub(crate) initializer: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceLineAnalysis {
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) construct: SourceConstruct,
    pub(crate) name: Option<String>,
    pub(crate) return_type: Option<String>,
    pub(crate) parameters: Vec<SourceSymbol>,
    pub(crate) variables: Vec<SourceSymbol>,
    pub(crate) call: Option<SourceCall>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum SourceLineAnalysisOutcome {
    Complete {
        analysis: Option<SourceLineAnalysis>,
        diagnostics: Vec<SourceDiagnostic>,
    },
    Incomplete {
        diagnostics: Vec<SourceDiagnostic>,
    },
    Cancelled,
}

pub(crate) trait PreparedLearning {
    fn analyze(&self, source: &str, line: usize) -> SourceLineAnalysisOutcome;
}

pub(crate) type PrepareLearning = fn(&str, &dyn Fn() -> bool) -> Box<dyn PreparedLearning>;
