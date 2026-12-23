use super::learning::PreparedProgram;
use crate::language_api::PreparedLearning;
use crate::languages::integration::{DEFAULT, Integration};

impl PreparedLearning for PreparedProgram {
    fn analyze(&self, source: &str, line: usize) -> crate::language_api::SourceLineAnalysisOutcome {
        self.analyze(source, line)
    }
}

fn prepare(source: &str, cancelled: &dyn Fn() -> bool) -> Box<dyn PreparedLearning> {
    Box::new(PreparedProgram::new(source, cancelled))
}

fn diagnostic_translation(message: &str) -> Option<(&'static str, &'static str)> {
    match message {
        "o programa deve começar com 'programa'" => Some((
            "The program must start with 'programa'",
            "El programa debe comenzar con 'programa'",
        )),
        _ => None,
    }
}

fn expected_context(context: &str) -> Option<(&'static str, &'static str)> {
    match context {
        " após 'programa'" => Some((" after 'programa'", " después de 'programa'")),
        " após 'inclua'" => Some((" after 'inclua'", " después de 'inclua'")),
        " após o bloco 'faca'" => Some((" after the 'faca' block", " después del bloque 'faca'")),
        " após 'para'" => Some((" after 'para'", " después de 'para'")),
        " após o início do 'para'" => Some((
            " after the start of 'para'",
            " después del inicio de 'para'",
        )),
        " após a condição do 'para'" => Some((
            " after the 'para' condition",
            " después de la condición de 'para'",
        )),
        " após o cabeçalho do 'para'" => Some((
            " after the 'para' header",
            " después del encabezado de 'para'",
        )),
        " após a expressão de 'escolha'" => Some((
            " after the 'escolha' expression",
            " después de la expresión de 'escolha'",
        )),
        " para fechar 'escolha'" => Some((" to close 'escolha'", " para cerrar 'escolha'")),
        _ => None,
    }
}

pub(crate) static INTEGRATION: Integration = Integration {
    prepare_learning: Some(prepare),
    expected_context: Some(expected_context),
    diagnostic_translation: Some(diagnostic_translation),
    ..DEFAULT
};
