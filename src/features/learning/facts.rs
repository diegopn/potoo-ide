use super::*;

pub(super) struct LearningFacts {
    pub(super) topic: LearningTopic,
    pub(super) name: Option<String>,
    pub(super) return_type: Option<String>,
    pub(super) parameters: Vec<LearningSymbol>,
    pub(super) variables: Vec<LearningSymbol>,
    pub(super) call: Option<SourceCall>,
}

pub(super) fn learning_facts(analysis: SourceLineAnalysis) -> LearningFacts {
    let topic = match analysis.construct {
        SourceConstruct::Program => LearningTopic::Program,
        SourceConstruct::Function => LearningTopic::Function,
        SourceConstruct::Procedure => LearningTopic::Procedure,
        SourceConstruct::VariableDeclaration => LearningTopic::Variable,
        SourceConstruct::Assignment => LearningTopic::Assignment,
        SourceConstruct::Input => LearningTopic::Input,
        SourceConstruct::Output => LearningTopic::Output,
        SourceConstruct::Decision => LearningTopic::Decision,
        SourceConstruct::Loop => LearningTopic::Loop,
        SourceConstruct::Return => LearningTopic::Return,
        SourceConstruct::Call | SourceConstruct::MethodCall => LearningTopic::Call,
        SourceConstruct::Import => LearningTopic::Import,
        SourceConstruct::Unrecognized | SourceConstruct::Other => LearningTopic::Unrecognized,
    };
    LearningFacts {
        topic,
        name: analysis.name,
        return_type: analysis.return_type,
        parameters: analysis
            .parameters
            .into_iter()
            .map(learning_symbol)
            .collect(),
        variables: analysis
            .variables
            .into_iter()
            .map(learning_symbol)
            .collect(),
        call: analysis.call,
    }
}

fn learning_symbol(symbol: SourceSymbol) -> LearningSymbol {
    LearningSymbol {
        name: symbol.name,
        type_name: symbol.type_name,
        is_constant: symbol.is_constant,
        by_reference: symbol.by_reference,
        dimensions: symbol
            .dimensions
            .into_iter()
            .map(|dimension| LearningDimension {
                lower_bound: dimension.lower_bound,
                upper_bound: dimension.upper_bound,
            })
            .collect(),
        initializer: symbol.initializer,
    }
}

pub(super) fn unrecognized_facts() -> LearningFacts {
    LearningFacts {
        topic: LearningTopic::Unrecognized,
        name: None,
        return_type: None,
        parameters: Vec::new(),
        variables: Vec::new(),
        call: None,
    }
}
