use crate::languages::model::{Language, ProjectTemplate};
use crate::languages::profile::LanguageProfile;

pub(crate) mod completion;
pub(crate) mod diagnostics;
pub(crate) mod examples;
pub(crate) mod learning;
mod messages;
pub(crate) mod runtime;
mod teaching;

const LEXER: crate::features::source::LexerConfig<'static> = crate::features::source::LexerConfig {
    line_comment_terminator: crate::features::source::LineCommentTerminator::LfOnly,
    line_endings: crate::features::source::LineEndingPolicy::LfOnly,
    block_comments: &[],
    quote_rules: &[
        crate::features::source::QuoteRule {
            delimiter: '"',
            escape: None,
            doubled_delimiter: false,
            allows_newlines: false,
            allows_escaped_newlines: false,
            allows_carriage_returns: false,
        },
        crate::features::source::QuoteRule {
            delimiter: '\'',
            escape: None,
            doubled_delimiter: false,
            allows_newlines: false,
            allows_escaped_newlines: false,
            allows_carriage_returns: false,
        },
    ],
    ..super::support::SLASH_LEXER
};

fn without_literals_and_comments(source: &str) -> String {
    use crate::features::source::{source_view, tokenize};
    source_view(source, &tokenize(source, &LEXER), false)
}

fn is_blank_or_line_comment(source: &str, line: usize) -> bool {
    let text = source
        .lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim();
    text.is_empty() || text.starts_with("//")
}

pub(crate) const LANGUAGE_KEYWORDS: &[&str] = &[
    "Algoritmo",
    "FinAlgoritmo",
    "Proceso",
    "FinProceso",
    "Definir",
    "Como",
    "Entero",
    "Enteros",
    "Entera",
    "Enteras",
    "Real",
    "Reales",
    "Logico",
    "Lógico",
    "Logicos",
    "Lógicos",
    "Logica",
    "Lógica",
    "Logicas",
    "Lógicas",
    "Caracter",
    "Carácter",
    "Caracteres",
    "Cadena",
    "Cadenas",
    "Texto",
    "Textos",
    "Numero",
    "Número",
    "Numeros",
    "Números",
    "Numerico",
    "Numérico",
    "Numericos",
    "Numéricos",
    "Numerica",
    "Numérica",
    "Numericas",
    "Numéricas",
    "Escribir",
    "Imprimir",
    "Mostrar",
    "Informar",
    "Leer",
    "Sin",
    "Saltar",
    "Bajar",
    "SinSaltar",
    "SinBajar",
    "Si",
    "Entonces",
    "Sino",
    "FinSi",
    "Mientras",
    "Hacer",
    "FinMientras",
    "Para",
    "Cada",
    "ParaCada",
    "Desde",
    "De",
    "En",
    "Hasta",
    "Con",
    "Paso",
    "FinPara",
    "Repetir",
    "Que",
    "Segun",
    "Según",
    "FinSegun",
    "FinSegún",
    "Caso",
    "SiEs",
    "Opcion",
    "Opción",
    "Otro",
    "Modo",
    "Dimension",
    "Dimensión",
    "Funcion",
    "Función",
    "FinFuncion",
    "FinFunción",
    "SubProceso",
    "FinSubProceso",
    "SubAlgoritmo",
    "FinSubAlgoritmo",
    "Por",
    "Valor",
    "Copia",
    "Referencia",
    "Verdadero",
    "Falso",
    "Esperar",
    "EsperarTecla",
    "Una",
    "Tecla",
    "Segundo",
    "Segundos",
    "Milisegundo",
    "Milisegundos",
    "Limpiar",
    "Borrar",
    "Pantalla",
    "LimpiarPantalla",
    "BorrarPantalla",
    "Es",
    "Son",
    "Par",
    "Impar",
    "Positivo",
    "Positiva",
    "Negativo",
    "Negativa",
    "Cero",
    "Divisible",
    "Multiplo",
    "Distinto",
    "Distinta",
    "A",
    "Igual",
    "Mayor",
    "Menor",
    "Fin",
    "Y",
    "O",
    "No",
    "Mod",
];

pub(crate) static PROFILE: LanguageProfile = LanguageProfile {
    messages: &messages::MESSAGES,
    library_knowledge: None,
    learning_suggestion: None,
    teaching: &teaching::RULES,
    language: Language::PseInt,
    key: "pseint",
    display_name: "PSeInt",
    file_name: "principal.psc",
    extension: "psc",
    sample: examples::SAMPLE,
    lexer: LEXER,
    case_sensitive_keywords: false,
    identifier_char: crate::languages::completion::is_identifier_char,
    keywords: LANGUAGE_KEYWORDS,
    diagnostics: diagnostics::analyze,
    localized_diagnostic: None,
    diagnostic_suggestion: None,
    adapt_syntax_message: None,
    source_line_code: crate::languages::support::source_line_code,
    source_statement_range: crate::languages::support::source_statement_range,
    is_blank_or_line_comment,
    without_literals_and_comments,
    case_sensitive_identifiers: false,
    declared_array_bounds: None,
    debugger_prefix: None,
    step_debugging: Some(runtime::execute),
    completion: Some(&completion::ADAPTER),
    execution: runtime::execute,
    learning: Some(learning::profile_adapter),
    default_template: ProjectTemplate::PseInt,
};

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn default_profile_accepts_mixed_case_and_exposes_supported_commands() {
        let source = "aLgOrItMo prueba\n dEfInIr x CoMo EnTeRo\n x <- 3\n SeGuN x HaCeR\n  CaSo 3: MoStRaR x\n  De OtRo MoDo: EsCrIbIr 0\n FiNsEgUn\nFiNaLgOrItMo";
        assert!(potoo_pseint_interpreter::check(source).is_ok());
        assert!(!PROFILE.case_sensitive_keywords);
        let catalog = (completion::ADAPTER.catalog)();
        assert_eq!(catalog.keywords, LANGUAGE_KEYWORDS);
        for keyword in [
            "Segun",
            "Dimension",
            "EsperarTecla",
            "LimpiarPantalla",
            "SubProceso",
        ] {
            assert!(catalog.keywords.contains(&keyword), "{keyword}");
        }
        for function in ["AZAR", "ALEATORIO", "CONCATENAR", "CONVERTIRATEXTO"] {
            assert!(catalog.functions.contains(&function), "{function}");
        }
    }

    #[test]
    fn masks_only_profile_comments_and_both_string_delimiters() {
        let source = "Escribir 'hola', \"mundo\" // oculto\n/* código */";
        let masked = without_literals_and_comments(source);
        assert!(!masked.contains("hola"));
        assert!(!masked.contains("mundo"));
        assert!(!masked.contains("oculto"));
        assert!(masked.contains("/* código */"));
        assert!(is_blank_or_line_comment("// comentário", 1));
        assert!(!is_blank_or_line_comment("# código", 1));
    }
}
