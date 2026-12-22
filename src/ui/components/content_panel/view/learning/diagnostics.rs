use super::*;

pub(crate) fn localize_learning_problem(
    problem: &crate::features::learning::LearningProblem,
    language: UiLanguage,
) -> (String, Option<String>) {
    use crate::features::learning::{LearningProblemKind, LearningProblemText};

    match &problem.text {
        LearningProblemText::ConstantCondition { always_true } => (
            tr(
                language,
                if *always_true {
                    "A condição é sempre verdadeira; o ramo alternativo pode nunca ser executado."
                } else {
                    "A condição é sempre falsa; o bloco pode nunca ser executado."
                },
            )
            .to_owned(),
            Some(
                tr(
                    language,
                    "Confira se a condição deveria comparar uma variável.",
                )
                .to_owned(),
            ),
        ),
        LearningProblemText::ConstantIndex {
            index,
            name,
            lower_bound,
            upper_bound,
        } => {
            let message = tr(
                language,
                "O índice {value} está fora dos limites de `{name}` ({lower} a {upper}).",
            )
            .replace("{value}", &index.to_string())
            .replace("{name}", name)
            .replace("{lower}", &lower_bound.to_string())
            .replace("{upper}", &upper_bound.to_string());
            (
                message,
                Some(
                    tr(
                        language,
                        "Use um índice entre {lower} e {upper} em `{name}`.",
                    )
                    .replace("{lower}", &lower_bound.to_string())
                    .replace("{upper}", &upper_bound.to_string())
                    .replace("{name}", name),
                ),
            )
        }
        LearningProblemText::InterpreterDiagnostic => {
            if let Some(message) = localize_glossa_diagnostic(&problem.message, language) {
                let suggestion = problem.suggestion.as_deref().and_then(|text| {
                    if language == UiLanguage::Portuguese {
                        Some(text.to_owned())
                    } else {
                        translate_interpreter_suggestion(text, language)
                    }
                });
                return (message, suggestion);
            }
            if language == UiLanguage::Portuguese {
                let message = match problem.message.as_str() {
                    "division by zero" => "divisão por zero".to_owned(),
                    "integer division by zero" => "divisão inteira por zero".to_owned(),
                    _ => problem.message.clone(),
                };
                return (message, problem.suggestion.clone());
            }
            let suggestion = problem
                .suggestion
                .as_deref()
                .and_then(|suggestion| translate_interpreter_suggestion(suggestion, language));
            if let Some(message) = translate_interpreter_diagnostic(&problem.message, language) {
                return (message, suggestion);
            }

            let summary = match problem.kind {
                LearningProblemKind::Syntax => "Há um problema de sintaxe nesta linha.",
                LearningProblemKind::Type => {
                    "O interpretador encontrou uma incompatibilidade de tipos nesta linha."
                }
                LearningProblemKind::Runtime => "A execução encontrou um problema nesta linha.",
                LearningProblemKind::StaticAnalysis => "A análise encontrou um aviso nesta linha.",
                LearningProblemKind::Analysis => "A análise não foi concluída para esta linha.",
                LearningProblemKind::Logic => "Índice fora dos limites",
                LearningProblemKind::PossibleLogic => "Possível problema lógico",
            };
            let detail = tr(
                language,
                "Detalhe original do interpretador (português): {message}",
            )
            .replace("{message}", &problem.message);
            (
                tr(language, summary).to_owned(),
                suggestion.or(Some(detail)),
            )
        }
        LearningProblemText::AnalysisIncomplete => (
            tr(
                language,
                "A análise foi interrompida antes de recuperar toda a estrutura do programa.",
            )
            .to_owned(),
            None,
        ),
    }
}

pub(crate) fn localize_glossa_diagnostic(message: &str, language: UiLanguage) -> Option<String> {
    let localized = |values: [&str; 3]| {
        values[match language {
            UiLanguage::Portuguese => 0,
            UiLanguage::English => 1,
            UiLanguage::Spanish => 2,
        }]
        .to_owned()
    };
    let exact = match message {
        "expected an expression" => [
            "Era esperada uma expressão.",
            "Expected an expression.",
            "Se esperaba una expresión.",
        ],
        "expected an identifier" => [
            "Era esperado um identificador.",
            "Expected an identifier.",
            "Se esperaba un identificador.",
        ],
        "expected the end of the line" => [
            "Era esperado o fim da linha.",
            "Expected the end of the line.",
            "Se esperaba el final de la línea.",
        ],
        "expected a declared data type or ΑΡΧΗ" => [
            "Era esperado um tipo de dado ou ΑΡΧΗ.",
            "Expected a declared data type or ΑΡΧΗ.",
            "Se esperaba un tipo de dato o ΑΡΧΗ.",
        ],
        "expected a function result type" => [
            "Era esperado o tipo de retorno da função.",
            "Expected a function result type.",
            "Se esperaba el tipo de retorno de la función.",
        ],
        "expected a Glossa statement" => [
            "Era esperada uma instrução Glossa.",
            "Expected a Glossa statement.",
            "Se esperaba una instrucción Glossa.",
        ],
        "expected a subprogram definition" => [
            "Era esperada uma definição de subprograma.",
            "Expected a subprogram definition.",
            "Se esperaba una definición de subprograma.",
        ],
        "array extents must be positive integer literals or constants" => [
            "As dimensões devem ser inteiros positivos literais ou constantes.",
            "Array extents must be positive integer literals or constants.",
            "Las dimensiones deben ser enteros positivos literales o constantes.",
        ],
        "array extents must be positive" => [
            "As dimensões devem ser positivas.",
            "Array extents must be positive.",
            "Las dimensiones deben ser positivas.",
        ],
        "a symbolic constant must have a literal value" => [
            "Uma constante simbólica deve ter um valor literal.",
            "A symbolic constant must have a literal value.",
            "Una constante simbólica debe tener un valor literal.",
        ],
        "unexpected end of source inside a block" => [
            "O código terminou antes do fechamento do bloco.",
            "Unexpected end of source inside a block.",
            "El código terminó antes del cierre del bloque.",
        ],
        "expression nesting exceeds the 256-level parser limit" => [
            "A expressão excede o limite de 256 níveis do analisador.",
            "Expression nesting exceeds the 256-level parser limit.",
            "La expresión supera el límite de 256 niveles del analizador.",
        ],
        "block nesting exceeds the 256-level parser limit" => [
            "O bloco excede o limite de 256 níveis do analisador.",
            "Block nesting exceeds the 256-level parser limit.",
            "El bloque supera el límite de 256 niveles del analizador.",
        ],
        "invalid integer division" => [
            "Divisão inteira inválida.",
            "Invalid integer division.",
            "División entera inválida.",
        ],
        "invalid integer remainder" => [
            "Resto inteiro inválido.",
            "Invalid integer remainder.",
            "Resto entero inválido.",
        ],
        "unterminated character literal" => [
            "Texto sem fechamento.",
            "Unterminated character literal.",
            "Texto sin cerrar.",
        ],
        "a scalar variable cannot be indexed" => [
            "Uma variável escalar não pode receber índices.",
            "A scalar variable cannot be indexed.",
            "Una variable escalar no admite índices.",
        ],
        "condition must have logical type" => [
            "A condição deve ser lógica.",
            "The condition must be logical.",
            "La condición debe ser lógica.",
        ],
        "a counted-loop step cannot be zero" => [
            "O passo do laço não pode ser zero.",
            "A counted-loop step cannot be zero.",
            "El paso del bucle no puede ser cero.",
        ],
        _ => ["", "", ""],
    };
    if !exact[0].is_empty() {
        return Some(localized(exact));
    }
    for (prefix, labels) in [
        (
            "unknown variable or constant ",
            [
                "Variável ou constante desconhecida",
                "Unknown variable or constant",
                "Variable o constante desconocida",
            ],
        ),
        (
            "unknown variable ",
            [
                "Variável desconhecida",
                "Unknown variable",
                "Variable desconocida",
            ],
        ),
        (
            "unknown array ",
            [
                "Arranjo desconhecido",
                "Unknown array",
                "Arreglo desconocido",
            ],
        ),
        (
            "unknown procedure ",
            [
                "Procedimento desconhecido",
                "Unknown procedure",
                "Procedimiento desconocido",
            ],
        ),
        (
            "unknown function ",
            [
                "Função desconhecida",
                "Unknown function",
                "Función desconocida",
            ],
        ),
    ] {
        if let Some(name) = message.strip_prefix(prefix) {
            return Some(format!("{}: {name}", localized(labels)));
        }
    }
    if let Some(name) = message
        .strip_prefix("variable ")
        .and_then(|s| s.strip_suffix(" is uninitialized"))
    {
        return Some(format!(
            "{}: {name}",
            localized([
                "Variável não inicializada",
                "Uninitialized variable",
                "Variable sin inicializar"
            ])
        ));
    }
    if let Some((index, bound)) = message
        .strip_prefix("array index ")
        .and_then(|s| s.split_once(" is outside 1..="))
    {
        return Some(format!(
            "{} {index} (1..={bound})",
            localized([
                "Índice fora dos limites",
                "Index out of bounds",
                "Índice fuera de límites"
            ])
        ));
    }
    if let Some(rest) = message.strip_prefix("built-in function ")
        && let Some(name) = rest.strip_suffix(" expects one argument")
    {
        return Some(format!(
            "{name}: {}",
            localized([
                "A função interna exige um argumento",
                "The built-in function expects one argument",
                "La función integrada requiere un argumento"
            ])
        ));
    }
    if let Some(name) = message.strip_prefix("argument shape does not match parameter ") {
        return Some(format!(
            "{}: {name}",
            localized([
                "As dimensões do argumento são incompatíveis",
                "Argument shape does not match the parameter",
                "Las dimensiones del argumento son incompatibles"
            ])
        ));
    }
    if let Some(rest) = message.strip_prefix("value of type ")
        && let Some((actual, expected)) = rest.split_once(" cannot be assigned to ")
    {
        return Some(format!(
            "{}: {actual} → {expected}",
            localized([
                "Tipos incompatíveis na atribuição",
                "Incompatible assignment types",
                "Tipos incompatibles en la asignación"
            ])
        ));
    }
    if let Some(rest) = message.strip_prefix("argument for ")
        && let Some((name, detail)) = rest.split_once(" has type ")
    {
        return Some(format!(
            "{} {name}: {detail}",
            localized([
                "Tipo incompatível no argumento",
                "Incompatible argument type",
                "Tipo incompatible en el argumento"
            ])
        ));
    }
    if let Some(rest) = message.strip_prefix("expected ")
        && let Some((expected, actual)) = rest.split_once(" array index(es), received ")
    {
        return Some(format!(
            "{}: {expected}; {}: {actual}",
            localized(["Índices esperados", "Expected indexes", "Índices esperados"]),
            localized(["recebidos", "received", "recibidos"])
        ));
    }
    if let Some(rest) = message.strip_suffix(" cannot be assigned")
        && let Some(name) = rest.strip_prefix("constant ")
    {
        return Some(format!(
            "{}: {name}",
            localized([
                "Não é possível atribuir valor à constante",
                "Cannot assign to constant",
                "No se puede asignar a la constante"
            ])
        ));
    }
    if let Some(rest) = message.strip_suffix(" is not a procedure") {
        return Some(format!(
            "{}: {rest}",
            localized([
                "Não é um procedimento",
                "Not a procedure",
                "No es un procedimiento"
            ])
        ));
    }
    if let Some(rest) = message.strip_suffix(" is not a function") {
        return Some(format!(
            "{}: {rest}",
            localized(["Não é uma função", "Not a function", "No es una función"])
        ));
    }
    if let Some((name, detail)) = message.split_once(" expects ")
        && let Some((expected, actual)) = detail.split_once(" argument(s), received ")
    {
        return Some(format!(
            "{name}: {} {expected}, {} {actual}",
            localized([
                "argumentos esperados",
                "arguments expected",
                "argumentos esperados"
            ]),
            localized(["recebidos", "received", "recibidos"])
        ));
    }
    None
}

#[cfg(test)]
mod glossa_localization_tests {
    use super::*;

    #[test]
    fn parser_messages_are_localized_without_losing_the_original_meaning() {
        for (source, expected) in [
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ (\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Se esperaba una expresión.",
            ),
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΛΑΘΟΣ: x\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Se esperaba un tipo de dato o ΑΡΧΗ.",
            ),
            (
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[0]\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
                "Las dimensiones deben ser positivas.",
            ),
        ] {
            let diagnostics = crate::languages::glossa::diagnostics::analyze(source);
            let message = &diagnostics[0].message;
            assert_eq!(
                localize_glossa_diagnostic(message, UiLanguage::Spanish).as_deref(),
                Some(expected),
                "{message}"
            );
            assert!(localize_glossa_diagnostic(message, UiLanguage::Portuguese).is_some());
            assert!(localize_glossa_diagnostic(message, UiLanguage::English).is_some());
        }
    }
}

fn translate_interpreter_diagnostic(message: &str, language: UiLanguage) -> Option<String> {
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
        "A chamada pertence à biblioteca Jerimum, mas ela não foi importada. Adicione `use \"jerimum\"` no início do arquivo." => {
            (
                "This call belongs to the Jerimum library, but it has not been imported. Add `use \"jerimum\"` near the start of the file.",
                "Esta llamada pertenece a la biblioteca Jerimum, pero no se ha importado. Añada `use \"jerimum\"` al inicio del archivo.",
            )
        }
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
        "tipo VisuAlg desconhecido" => ("Unknown VisuAlg type", "Tipo de VisuAlg desconocido"),
        "esperado um limite inteiro constante para o vetor" => (
            "Expected a constant integer bound for the array",
            "Se esperaba un límite entero constante para el vector",
        ),
        "o programa deve começar com 'programa'" => (
            "The program must start with 'programa'",
            "El programa debe comenzar con 'programa'",
        ),
        "esperado ':' ou bloco após o rótulo do caso" => (
            "Expected ':' or a block after the case label",
            "Se esperaba ':' o un bloque después de la etiqueta del caso",
        ),
        "esperado 'caso', 'outrocaso' ou 'fimescolha'" => (
            "Expected 'caso', 'outrocaso', or 'fimescolha'",
            "Se esperaba 'caso', 'outrocaso' o 'fimescolha'",
        ),
        "esperado 'var', 'arquivo', uma rotina ou 'inicio'" => (
            "Expected 'var', 'arquivo', a routine, or 'inicio'",
            "Se esperaba 'var', 'arquivo', una rutina o 'inicio'",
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
        "a declaração 'arquivo' só pode aparecer uma vez" => (
            "The 'arquivo' declaration can appear only once",
            "La declaración 'arquivo' solo puede aparecer una vez",
        ),
        "'outrocaso' deve ser o último bloco de 'escolha'" => (
            "'outrocaso' must be the last block in 'escolha'",
            "'outrocaso' debe ser el último bloque de 'escolha'",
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
                });
            }
            if let Some(translated) = translate_expected_token(message, language) {
                return Some(translated);
            }
            return None;
        }
    };
    Some(match language {
        UiLanguage::English => translated.0.to_owned(),
        UiLanguage::Spanish => translated.1.to_owned(),
        UiLanguage::Portuguese => message.to_owned(),
    })
}

fn translate_interpreter_suggestion(suggestion: &str, language: UiLanguage) -> Option<String> {
    if let Some(key) = crate::languages::glossa::diagnostics::suggestion_key(suggestion) {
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
        "Informe o valor ou a expressão que será exibida após `escreva`." => Some(
            tr(
                language,
                "Informe o valor ou a expressão que será exibida após `escreva`.",
            )
            .to_owned(),
        ),
        "Informe o valor ou a expressão que será exibida após `imprima`." => Some(
            tr(
                language,
                "Informe o valor ou a expressão que será exibida após `imprima`.",
            )
            .to_owned(),
        ),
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

fn translate_expected_token(message: &str, language: UiLanguage) -> Option<String> {
    let expected = message.strip_prefix("esperado '")?;
    let (token, context) = expected.split_once('\'')?;
    let context_translation = match context {
        "" => ("", ""),
        " após 'programa'" => (" after 'programa'", " después de 'programa'"),
        " após o nome da função" => (
            " after the function name",
            " después del nombre de la función",
        ),
        " após a dimensão do parâmetro" => (
            " after the parameter dimension",
            " después de la dimensión del parámetro",
        ),
        " após os parâmetros" => (" after the parameters", " después de los parámetros"),
        " após 'inclua'" => (" after 'inclua'", " después de 'inclua'"),
        " após o bloco 'faca'" => (" after the 'faca' block", " después del bloque 'faca'"),
        " após 'para'" => (" after 'para'", " después de 'para'"),
        " após o início do 'para'" => (
            " after the start of 'para'",
            " después del inicio de 'para'",
        ),
        " após a condição do 'para'" => (
            " after the 'para' condition",
            " después de la condición de 'para'",
        ),
        " após o cabeçalho do 'para'" => (
            " after the 'para' header",
            " después del encabezado de 'para'",
        ),
        " após a expressão de 'escolha'" => (
            " after the 'escolha' expression",
            " después de la expresión de 'escolha'",
        ),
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
        " para fechar 'escolha'" => (" to close 'escolha'", " para cerrar 'escolha'"),
        " para fechar o caso" => (" to close the case", " para cerrar el caso"),
        _ => return None,
    };
    let (context, punctuation) = match language {
        UiLanguage::English => (context_translation.0, "."),
        UiLanguage::Spanish => (context_translation.1, "."),
        UiLanguage::Portuguese => return Some(message.to_owned()),
    };
    let subject = match language {
        UiLanguage::English => "Expected",
        UiLanguage::Spanish => "Se esperaba",
        UiLanguage::Portuguese => unreachable!(),
    };
    Some(format!("{subject} '{token}'{context}{punctuation}"))
}
