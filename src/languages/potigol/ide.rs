use crate::language_api::PreparedLearning;
use crate::languages::integration::{DEFAULT, Integration, WorkspaceTool};

impl PreparedLearning for super::learning::PreparedProgram {
    fn analyze(&self, source: &str, line: usize) -> crate::language_api::SourceLineAnalysisOutcome {
        self.analyze(source, line)
    }
}

fn prepare(source: &str, cancelled: &dyn Fn() -> bool) -> Box<dyn PreparedLearning> {
    Box::new(super::learning::PreparedProgram::new(source, cancelled))
}

fn diagnostic_translation(message: &str) -> Option<(&'static str, &'static str)> {
    match message {
        "A chamada pertence à biblioteca Jerimum, mas ela não foi importada. Adicione `use \"jerimum\"` no início do arquivo." => {
            Some((
                "This call belongs to the Jerimum library, but it has not been imported. Add `use \"jerimum\"` near the start of the file.",
                "Esta llamada pertenece a la biblioteca Jerimum, pero no se ha importado. Añada `use \"jerimum\"` al inicio del archivo.",
            ))
        }
        _ => None,
    }
}

fn suggestion_key(text: &str) -> Option<&'static str> {
    match text {
        "Informe o valor ou a expressão que será exibida após `escreva`." => {
            Some("Informe o valor ou a expressão que será exibida após `escreva`.")
        }
        "Informe o valor ou a expressão que será exibida após `imprima`." => {
            Some("Informe o valor ou a expressão que será exibida após `imprima`.")
        }
        _ => None,
    }
}

pub(crate) static INTEGRATION: Integration = Integration {
    prepare_learning: Some(prepare),
    release_cached_analysis: Some(super::analysis_cache::release),
    tool: WorkspaceTool::GamePreview,
    suggestion_key: Some(suggestion_key),
    diagnostic_translation: Some(diagnostic_translation),
    ..DEFAULT
};
