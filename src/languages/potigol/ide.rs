use crate::languages::integration::{DEFAULT, Integration, WorkspaceTool};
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
    tool: WorkspaceTool::GamePreview,
    suggestion_key: Some(suggestion_key),
    diagnostic_translation: Some(diagnostic_translation),
    ..DEFAULT
};
