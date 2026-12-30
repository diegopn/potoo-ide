use crate::features::source::SourceIndex;
use crate::languages::integration::{DEFAULT, Integration};

fn last_code_location(source: &str, line_count: usize) -> Option<(usize, usize)> {
    let view = crate::languages::editor::masked_source(
        source,
        crate::languages::editor::native_regions!(potoo_visualg_interpreter),
        false,
    );
    let index = SourceIndex::new(&view);
    (1..=line_count).rev().find_map(|line| {
        index
            .line_text(line)?
            .chars()
            .position(|c| !c.is_whitespace())
            .map(|column| (line, column + 1))
    })
}

fn diagnostic_translation(message: &str) -> Option<(&'static str, &'static str)> {
    match message {
        "esperado 'caso', 'outrocaso' ou 'fimescolha'" => Some((
            "Expected 'caso', 'outrocaso', or 'fimescolha'",
            "Se esperaba 'caso', 'outrocaso' o 'fimescolha'",
        )),
        "esperado 'var', 'arquivo', uma rotina ou 'inicio'" => Some((
            "Expected 'var', 'arquivo', a routine, or 'inicio'",
            "Se esperaba 'var', 'arquivo', una rutina o 'inicio'",
        )),
        "a declaração 'arquivo' só pode aparecer uma vez" => Some((
            "The 'arquivo' declaration can appear only once",
            "La declaración 'arquivo' solo puede aparecer una vez",
        )),
        "'outrocaso' deve ser o último bloco de 'escolha'" => Some((
            "'outrocaso' must be the last block in 'escolha'",
            "'outrocaso' debe ser el último bloque de 'escolha'",
        )),
        "tipo VisuAlg desconhecido" => {
            Some(("Unknown VisuAlg type", "Tipo de VisuAlg desconocido"))
        }
        _ => None,
    }
}

pub(crate) static INTEGRATION: Integration = Integration {
    last_code_location: Some(last_code_location),
    diagnostic_translation: Some(diagnostic_translation),
    ..DEFAULT
};
