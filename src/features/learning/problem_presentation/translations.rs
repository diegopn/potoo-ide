use super::*;

pub(crate) fn translate_interpreter_diagnostic(
    message: &str,
    language: UiLanguage,
    dialect: crate::language_api::Language,
) -> Option<String> {
    if let Some((english, spanish)) = crate::languages::integration::for_language(dialect)
        .diagnostic_translation
        .and_then(|translate| translate(message))
    {
        return Some(localized_diagnostic(language, english, spanish, message));
    }
    let translated = match message {
        "divisão por zero" => ("Division by zero", "División por cero"),
        "divisão inteira por zero" => ("Integer division by zero", "División entera por cero"),
        "division by zero" => ("Division by zero", "División por cero"),
        "integer division by zero" => ("Integer division by zero", "División entera por cero"),
        "Comentário de bloco sem fechamento" => {
            ("Unclosed block comment", "Comentario de bloque sin cerrar")
        }
        "resto de divisão por zero" => ("Remainder by zero", "Resto de una división por cero"),
        "estouro na operação inteira" => (
            "Integer operation overflow.",
            "Desbordamiento en una operación entera.",
        ),
        "estouro em operação com inteiros" => (
            "Integer operation overflow.",
            "Desbordamiento en una operación entera.",
        ),
        "estouro em divisão inteira" => (
            "Integer division overflow.",
            "Desbordamiento en una división entera.",
        ),
        "estouro ao negar inteiro" => (
            "Integer negation overflow.",
            "Desbordamiento al negar un entero.",
        ),
        "resultado real fora do limite" => (
            "Real result is out of range.",
            "El resultado real está fuera de rango.",
        ),
        "índice de vetor negativo" => (
            "Array index cannot be negative",
            "El índice no puede ser negativo",
        ),
        "número fora do limite de inteiro" => (
            "Number is outside the integer range",
            "El número está fuera del rango de enteros",
        ),
        "não é possível comparar estes valores" => (
            "These values cannot be compared",
            "No se pueden comparar estos valores",
        ),
        "índice fora dos limites" | "índice de vetor fora do limite" => (
            "Array index out of bounds",
            "Índice de vector fuera de los límites",
        ),
        "variável não declarada" => ("Variable is not declared", "La variable no está declarada"),
        "esperada uma expressão" | "esperava uma expressão" => {
            ("Expected an expression", "Se esperaba una expresión")
        }
        "esperado um identificador" => ("Expected an identifier", "Se esperaba un identificador"),
        "esperado o nome da função" => (
            "Expected the function name",
            "Se esperaba el nombre de la función",
        ),
        "esperado o nome do parâmetro" => (
            "Expected the parameter name",
            "Se esperaba el nombre del parámetro",
        ),
        "esperado o nome da variável" => (
            "Expected the variable name",
            "Se esperaba el nombre de la variable",
        ),
        "esperado o nome da biblioteca" => (
            "Expected the library name",
            "Se esperaba el nombre de la biblioteca",
        ),
        "esperado o nome do algoritmo entre aspas" => (
            "Expected the algorithm name in quotation marks",
            "Se esperaba el nombre del algoritmo entre comillas",
        ),
        "esperado o nome do arquivo entre aspas" => (
            "Expected the file name in quotation marks",
            "Se esperaba el nombre del archivo entre comillas",
        ),
        "esperado um apelido para a biblioteca" => (
            "Expected a library alias",
            "Se esperaba un alias para la biblioteca",
        ),
        "esperado o tipo da variável" => (
            "Expected the variable type",
            "Se esperaba el tipo de la variable",
        ),
        "tipo de variável desconhecido" => {
            ("Unknown variable type", "Tipo de variable desconocido")
        }
        "esperado um tipo: inteiro, real, caractere ou logico" => (
            "Expected a type: integer, real, character, or logical",
            "Se esperaba un tipo: entero, real, carácter o lógico",
        ),
        "esperado um limite inteiro constante para o vetor" => (
            "Expected a constant integer bound for the array",
            "Se esperaba un límite entero constante para el vector",
        ),
        "esperado o fim da linha" => (
            "Expected the end of the line",
            "Se esperaba el fin de la línea",
        ),
        "esperada uma nova linha ou ';' entre instruções" => (
            "Expected a new line or ';' between statements",
            "Se esperaba una nueva línea o ';' entre instrucciones",
        ),
        "há código depois do fim do programa" => (
            "There is code after the end of the program",
            "Hay código después del final del programa",
        ),
        "programa excede o limite de blocos aninhados" => (
            "The program exceeds the nested block limit",
            "El programa supera el límite de bloques anidados",
        ),
        "expressão excede o limite de aninhamento" => (
            "The expression exceeds the nesting limit",
            "La expresión supera el límite de anidamiento",
        ),
        "palavra reservada não pode ser usada como identificador" => (
            "A reserved word cannot be used as an identifier",
            "No se puede usar una palabra reservada como identificador",
        ),
        "vetores podem ter no máximo duas dimensões" => (
            "Arrays can have at most two dimensions",
            "Los vectores pueden tener como máximo dos dimensiones",
        ),
        "a função precisa declarar o tipo do resultado" => (
            "The function must declare its result type",
            "La función debe declarar el tipo de resultado",
        ),
        "um procedimento não declara tipo de retorno" => (
            "A procedure does not declare a return type",
            "Un procedimiento no declara tipo de retorno",
        ),
        "o valor não é um vetor" => ("The value is not an array", "El valor no es un vector"),
        "esperada uma matriz" => ("Expected a matrix", "Se esperaba una matriz"),
        "texto não terminado" => ("Unterminated string", "Cadena sin terminar"),
        "texto não terminado antes do fim da linha" => (
            "String not terminated before the end of the line",
            "Cadena sin terminar antes del final de la línea",
        ),
        "caractere não terminado" => ("Unterminated character literal", "Carácter sin terminar"),
        "literal de caracter deve conter um caractere" => (
            "A character literal must contain one character",
            "Un literal de carácter debe contener un carácter",
        ),
        "sequência de escape incompleta" => (
            "Incomplete escape sequence",
            "Secuencia de escape incompleta",
        ),
        _ => {
            if let Some(name) = message
                .strip_prefix("variável '")
                .and_then(|rest| rest.strip_suffix("' não declarada"))
            {
                return Some(match language {
                    UiLanguage::English => format!("Variable `{name}` is not declared"),
                    UiLanguage::Spanish => format!("La variable `{name}` no está declarada"),
                    UiLanguage::Portuguese => message.to_owned(),
                    _ => crate::localization::diagnostic_text(
                        language.key(),
                        "Variable %name% is not declared",
                    )
                    .unwrap_or_else(|| "Variable %name% is not declared".to_owned())
                    .replace("%name%", &format!("`{name}`")),
                });
            }
            if let Some(translated) = translate_expected_token(message, language, dialect) {
                return Some(translated);
            }
            return None;
        }
    };
    Some(localized_diagnostic(
        language,
        translated.0,
        translated.1,
        message,
    ))
}

fn localized_diagnostic(
    language: UiLanguage,
    english: &str,
    spanish: &str,
    original: &str,
) -> String {
    match language {
        UiLanguage::English => english.to_owned(),
        UiLanguage::Spanish => spanish.to_owned(),
        UiLanguage::Portuguese => original.to_owned(),
        _ => crate::localization::diagnostic_text(language.key(), english)
            .unwrap_or_else(|| english.to_owned()),
    }
}

pub(super) fn translate_interpreter_suggestion(
    suggestion: &str,
    language: UiLanguage,
    dialect: crate::language_api::Language,
) -> Option<String> {
    if let Some(key) = crate::languages::integration::for_language(dialect)
        .suggestion_key
        .and_then(|key| key(suggestion))
    {
        return Some(tr(language, key).to_owned());
    }
    match suggestion {
        "Confira se o divisor pode ser zero antes de fazer a divisão." => Some(
            tr(
                language,
                "Confira se o divisor pode ser zero antes de fazer a divisão.",
            )
            .to_owned(),
        ),
        "Adicione `*/` para fechar o comentário de bloco." => {
            Some(tr(language, "Adicione `*/` para fechar o comentário de bloco.").to_owned())
        }
        "Informe um valor ou uma expressão nesta posição."
        | "Confira se os parênteses estão fechados."
        | "Confira se os colchetes estão fechados." => Some(
            tr(
                language,
                match suggestion {
                    "Informe um valor ou uma expressão nesta posição." => {
                        "Informe um valor ou uma expressão nesta posição."
                    }
                    "Confira se os parênteses estão fechados." => {
                        "Confira se os parênteses estão fechados."
                    }
                    _ => "Confira se os colchetes estão fechados.",
                },
            )
            .to_owned(),
        ),
        _ => None,
    }
}

fn translate_expected_token(
    message: &str,
    language: UiLanguage,
    dialect: crate::language_api::Language,
) -> Option<String> {
    let expected = message.strip_prefix("esperado '")?;
    let (token, context) = expected.split_once('\'')?;
    let context_translation = match context {
        "" => ("", ""),
        " após o nome da função" => (
            " after the function name",
            " después del nombre de la función",
        ),
        " após a dimensão do parâmetro" => (
            " after the parameter dimension",
            " después de la dimensión del parámetro",
        ),
        " após os parâmetros" => (" after the parameters", " después de los parámetros"),
        " após o tamanho do vetor" => (" after the array size", " después del tamaño del vector"),
        " após a condição" => (" after the condition", " después de la condición"),
        " após os argumentos" => (" after the arguments", " después de los argumentos"),
        " após o índice" => (" after the index", " después del índice"),
        " após a expressão" => (" after the expression", " después de la expresión"),
        " após os valores" => (" after the values", " después de los valores"),
        " antes do fim do arquivo" => (
            " before the end of the file",
            " antes del final del archivo",
        ),
        " antes da lista de argumentos" => (
            " before the argument list",
            " antes de la lista de argumentos",
        ),
        " para fechar o programa" => (" to close the program", " para cerrar el programa"),
        " para fechar o bloco" => (" to close the block", " para cerrar el bloque"),
        " para fechar o caso" => (" to close the case", " para cerrar el caso"),
        _ => crate::languages::integration::for_language(dialect)
            .expected_context
            .and_then(|translate| translate(context))?,
    };
    if language == UiLanguage::Portuguese {
        return Some(message.to_owned());
    }
    let context = if context_translation.0.is_empty() {
        String::new()
    } else {
        localized_diagnostic(
            language,
            context_translation.0,
            context_translation.1,
            context,
        )
    };
    let subject = match language {
        UiLanguage::English => "Expected".to_owned(),
        UiLanguage::Spanish => "Se esperaba".to_owned(),
        _ => crate::localization::diagnostic_text(language.key(), "Expected")
            .unwrap_or_else(|| "Expected".to_owned()),
    };
    Some(format!("{subject} '{token}'{context}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::languages::model::Language;

    #[test]
    fn new_locales_translate_diagnostics_and_preserve_identifiers() {
        for language in [
            UiLanguage::French,
            UiLanguage::Russian,
            UiLanguage::Arabic,
            UiLanguage::German,
            UiLanguage::Greek,
        ] {
            let division =
                translate_interpreter_diagnostic("divisão por zero", language, Language::Portugol)
                    .expect("division diagnostic");
            assert_ne!(division, "Division by zero", "{language:?}");
            let variable = translate_interpreter_diagnostic(
                "variável 'total' não declarada",
                language,
                Language::Portugol,
            )
            .expect("variable diagnostic");
            assert!(variable.contains("total"), "{language:?}");
            assert!(!variable.contains("%name%"), "{language:?}");
            let expected = translate_interpreter_diagnostic(
                "esperado ')' após a condição",
                language,
                Language::Portugol,
            )
            .expect("expected token diagnostic");
            assert!(expected.contains("')'"), "{language:?}");
            assert!(!expected.starts_with("Expected"), "{language:?}");
        }
    }
}
