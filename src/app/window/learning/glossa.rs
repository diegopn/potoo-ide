use super::{LearningHint, LearningTopic, UiLanguage};

type Translations = [&'static str; 3];

fn localize(values: Translations, language: UiLanguage) -> String {
    values[match language {
        UiLanguage::Portuguese => 0,
        UiLanguage::English => 1,
        UiLanguage::Spanish => 2,
    }]
    .to_owned()
}

// Match complete identifiers even when whitespace separates the name and '('.
fn has_function(expression: &str, function: &str) -> bool {
    let masked = crate::languages::glossa::views::without_literals_and_comments(expression);
    let mut rest = masked.as_str();
    while let Some(start) = rest.find(|c: char| c.is_alphabetic() || c == '_') {
        rest = &rest[start..];
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        if word.to_uppercase() == function && tail.trim_start().starts_with('(') {
            return true;
        }
        rest = tail;
    }
    false
}

fn base_copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    if matches!(
        hint.topic,
        LearningTopic::Function | LearningTopic::Procedure
    ) {
        let name = hint.name.as_deref().unwrap_or("?");
        let params = hint
            .parameters
            .iter()
            .map(|p| {
                super::copy::format_learning_symbol(
                    p,
                    crate::languages::model::Language::Glossa,
                    language,
                    true,
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let (description, concept, experiment) = if hint.topic == LearningTopic::Function {
            (
                [
                    "A função recebe argumentos e devolve um valor por atribuição ao próprio nome.",
                    "The function receives arguments and returns a value by assigning to its own name.",
                    "La función recibe argumentos y devuelve un valor mediante una asignación a su nombre.",
                ],
                [
                    "Os dados locais pertencem a cada chamada. Argumentos de funções são apenas de entrada. Constantes globais ficam disponíveis.",
                    "Local data belongs to each call. Function arguments are input-only. Global constants are available.",
                    "Los datos locales pertenecen a cada llamada. Los argumentos de funciones son solo de entrada. Las constantes globales están disponibles.",
                ],
                [
                    "Teste um caso base e uma chamada recursiva com entrada pequena.",
                    "Test a base case and a recursive call with small input.",
                    "Prueba un caso base y una llamada recursiva con una entrada pequeña.",
                ],
            )
        } else {
            (
                [
                    "O procedimento executa ações com os parâmetros informados.",
                    "The procedure performs actions using its parameters.",
                    "El procedimiento ejecuta acciones con los parámetros indicados.",
                ],
                [
                    "Os argumentos são copiados para a chamada. Ao terminar, alterações são copiadas de volta aos argumentos que são variáveis. Variáveis do programa principal não são visíveis na rotina.",
                    "Arguments are copied into the call. On completion, changes are copied back to variable arguments. Main-program variables are not visible in the routine.",
                    "Los argumentos se copian a la llamada. Al terminar, los cambios se copian a los argumentos que son variables. Las variables principales no son visibles en la rutina.",
                ],
                [
                    "Passe uma variável ao procedimento e confira seu valor após a chamada.",
                    "Pass a variable to the procedure and inspect its value after the call.",
                    "Pasa una variable al procedimiento y comprueba su valor después de la llamada.",
                ],
            )
        };
        let signature = match hint.return_type.as_deref() {
            Some(result) => format!("{name}({params}): {result}"),
            None => format!("{name}({params})"),
        };
        return Some((
            format!("{signature} — {}", localize(description, language)),
            localize(concept, language),
            localize(experiment, language),
        ));
    }
    if hint.topic == LearningTopic::Variable {
        if hint.variables.iter().any(|variable| variable.is_constant) {
            return Some((
                localize(
                    [
                        "Esta declaração associa um nome a um valor constante.",
                        "This declaration associates a name with a constant value.",
                        "Esta declaración asocia un nombre a un valor constante.",
                    ],
                    language,
                ),
                localize(
                    [
                        "O valor literal permanece fixo no escopo da declaração e pode ser usado em dimensões.",
                        "The literal value remains fixed in the declaration's scope and can be used in dimensions.",
                        "El valor literal permanece fijo en el ámbito de la declaración y puede usarse en dimensiones.",
                    ],
                    language,
                ),
                localize(
                    [
                        "Altere a constante e observe as dimensões ou cálculos que a utilizam.",
                        "Change the constant and observe the dimensions or calculations that use it.",
                        "Cambia la constante y observa las dimensiones o cálculos que la utilizan.",
                    ],
                    language,
                ),
            ));
        }
        let ty = hint
            .variables
            .first()
            .map(|v| v.type_name.as_str())
            .unwrap_or("?");
        let meaning = match ty.to_uppercase().as_str() {
            "ΑΚΕΡΑΙΕΣ" => ["inteiros", "integers", "enteros"],
            "ΠΡΑΓΜΑΤΙΚΕΣ" => ["números reais", "real numbers", "números reales"],
            "ΧΑΡΑΚΤΗΡΕΣ" => ["caracteres", "characters", "caracteres"],
            "ΛΟΓΙΚΕΣ" => ["valores lógicos", "logical values", "valores lógicos"],
            _ => [
                "valores do tipo declarado",
                "values of the declared type",
                "valores del tipo declarado",
            ],
        };
        return Some((
            format!("{ty}: {}.", localize(meaning, language)),
            localize(
                [
                    "Cada nome declara uma variável desse tipo. Dimensões entre colchetes definem vetores ou matrizes com índices a partir de 1.",
                    "Each name declares a variable of this type. Bracketed dimensions define arrays with indices starting at 1.",
                    "Cada nombre declara una variable de este tipo. Las dimensiones entre corchetes definen arreglos con índices desde 1.",
                ],
                language,
            ),
            localize(
                [
                    "Declare um vetor e uma matriz e acesse o primeiro e o último elemento.",
                    "Declare a vector and a matrix and access their first and last elements.",
                    "Declara un vector y una matriz y accede al primer y último elemento.",
                ],
                language,
            ),
        ));
    }
    if hint.topic == LearningTopic::Assignment {
        return Some((
            localize(
                [
                    "<- avalia a expressão à direita e armazena o resultado no destino à esquerda.",
                    "<- evaluates the expression on the right and stores the result in the target on the left.",
                    "<- evalúa la expresión de la derecha y guarda el resultado en el destino de la izquierda.",
                ],
                language,
            ),
            localize(
                [
                    "O destino pode ser uma variável ou um elemento indexado. O valor deve ser compatível com o tipo declarado.",
                    "The target can be a variable or an indexed element. The value must match the declared type.",
                    "El destino puede ser una variable o un elemento indexado. El valor debe ser compatible con el tipo declarado.",
                ],
                language,
            ),
            localize(
                [
                    "Some 1 ao valor de uma variável e observe seu novo valor.",
                    "Add 1 to a variable and observe its new value.",
                    "Suma 1 al valor de una variable y observa su nuevo valor.",
                ],
                language,
            ),
        ));
    }
    let name = hint.name.as_deref().unwrap_or_default();
    let (explanation, concept, experiment): (Translations, Translations, Translations) = match name
    {
        "ΠΡΟΓΡΑΜΜΑ" | "ΑΡΧΗ" | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ" | "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ" | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => {
            (
                match name {
                    "ΠΡΟΓΡΑΜΜΑ" => [
                        "ΠΡΟΓΡΑΜΜΑ dá um nome ao programa.",
                        "ΠΡΟΓΡΑΜΜΑ names the program.",
                        "ΠΡΟΓΡΑΜΜΑ da nombre al programa.",
                    ],
                    "ΑΡΧΗ" => [
                        "ΑΡΧΗ inicia o bloco de instruções.",
                        "ΑΡΧΗ starts the statement block.",
                        "ΑΡΧΗ inicia el bloque de instrucciones.",
                    ],
                    _ => [
                        "Esta linha encerra o bloco correspondente.",
                        "This line closes the corresponding block.",
                        "Esta línea cierra el bloque correspondiente.",
                    ],
                },
                [
                    "As declarações vêm antes de ΑΡΧΗ. O terminador delimita o fim do programa ou subprograma.",
                    "Declarations precede ΑΡΧΗ. The terminator marks the end of the program or subprogram.",
                    "Las declaraciones preceden a ΑΡΧΗ. El terminador marca el fin del programa o subprograma.",
                ],
                [
                    "Observe onde começam as instruções e onde termina cada rotina.",
                    "Observe where statements begin and each routine ends.",
                    "Observa dónde empiezan las instrucciones y termina cada rutina.",
                ],
            )
        }
        "ΣΤΑΘΕΡΕΣ" => (
            [
                "Esta seção declara constantes simbólicas.",
                "This section declares symbolic constants.",
                "Esta sección declara constantes simbólicas.",
            ],
            [
                "Cada constante recebe um valor literal que permanece fixo.",
                "Each constant receives a literal value that remains fixed.",
                "Cada constante recibe un valor literal que permanece fijo.",
            ],
            [
                "Altere uma constante e observe os cálculos que a utilizam.",
                "Change a constant and observe the calculations that use it.",
                "Cambia una constante y observa los cálculos que la utilizan.",
            ],
        ),
        "ΜΕΤΑΒΛΗΤΕΣ" => (
            [
                "Esta seção declara as variáveis e seus tipos.",
                "This section declares variables and their types.",
                "Esta sección declara las variables y sus tipos.",
            ],
            [
                "Os tipos disponíveis são inteiro, real, caractere e lógico. Vetores e matrizes usam dimensões entre colchetes.",
                "The types are integer, real, character and logical. Arrays use dimensions in brackets.",
                "Los tipos son entero, real, carácter y lógico. Los arreglos usan dimensiones entre corchetes.",
            ],
            [
                "Declare um vetor e uma matriz. Os índices começam em 1 e terminam na dimensão declarada.",
                "Declare a vector and a matrix. Indices start at 1 and end at the declared dimension.",
                "Declara un vector y una matriz. Los índices empiezan en 1 y terminan en la dimensión declarada.",
            ],
        ),
        "ΤΕΛΟΣ_ΑΝ" => (
            [
                "ΤΕΛΟΣ_ΑΝ encerra o bloco condicional.",
                "ΤΕΛΟΣ_ΑΝ closes the conditional block.",
                "ΤΕΛΟΣ_ΑΝ cierra el bloque condicional.",
            ],
            [
                "A execução continua após o terminador, independentemente do ramo escolhido.",
                "Execution continues after the terminator regardless of the branch selected.",
                "La ejecución continúa después del terminador independientemente de la rama elegida.",
            ],
            [
                "Teste condições verdadeiras e falsas e observe a instrução após ΤΕΛΟΣ_ΑΝ.",
                "Try true and false conditions and observe the statement after ΤΕΛΟΣ_ΑΝ.",
                "Prueba condiciones verdaderas y falsas y observa la instrucción después de ΤΕΛΟΣ_ΑΝ.",
            ],
        ),
        "ΑΛΛΙΩΣ_ΑΝ" | "ΑΛΛΙΩΣ" | "ΑΝ" => (
            [
                "ΑΝ testa uma condição. ΑΛΛΙΩΣ_ΑΝ testa outra e ΑΛΛΙΩΣ cobre os demais casos.",
                "ΑΝ tests a condition. ΑΛΛΙΩΣ_ΑΝ tests another and ΑΛΛΙΩΣ handles remaining cases.",
                "ΑΝ prueba una condición. ΑΛΛΙΩΣ_ΑΝ prueba otra y ΑΛΛΙΩΣ cubre los demás casos.",
            ],
            [
                "ΤΕΛΟΣ_ΑΝ encerra a seleção condicional. Só o primeiro ramo verdadeiro é executado.",
                "ΤΕΛΟΣ_ΑΝ closes the conditional. Only the first true branch runs.",
                "ΤΕΛΟΣ_ΑΝ cierra la condición. Solo se ejecuta la primera rama verdadera.",
            ],
            [
                "Teste valores que ativem cada ramo.",
                "Try values that activate each branch.",
                "Prueba valores que activen cada rama.",
            ],
        ),
        "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ" => (
            [
                "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ encerra a seleção ΕΠΙΛΕΞΕ.",
                "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ closes the ΕΠΙΛΕΞΕ selection.",
                "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ cierra la selección ΕΠΙΛΕΞΕ.",
            ],
            [
                "A execução continua após o bloco de seleção.",
                "Execution continues after the selection block.",
                "La ejecución continúa después del bloque de selección.",
            ],
            [
                "Teste uma alternativa e o caso ΑΛΛΙΩΣ e observe a instrução seguinte.",
                "Try an alternative and the ΑΛΛΙΩΣ case and observe the next statement.",
                "Prueba una alternativa y el caso ΑΛΛΙΩΣ y observa la instrucción siguiente.",
            ],
        ),
        "ΕΠΙΛΕΞΕ" | "ΠΕΡΙΠΤΩΣΗ" => (
            [
                "ΕΠΙΛΕΞΕ compara um valor com as alternativas de ΠΕΡΙΠΤΩΣΗ.",
                "ΕΠΙΛΕΞΕ compares a value with the ΠΕΡΙΠΤΩΣΗ alternatives.",
                "ΕΠΙΛΕΞΕ compara un valor con las alternativas de ΠΕΡΙΠΤΩΣΗ.",
            ],
            [
                "Uma alternativa pode ser um valor ou um intervalo inclusivo. ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ trata os valores restantes.",
                "An alternative can be a value or an inclusive range. ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ handles remaining values.",
                "Una alternativa puede ser un valor o un intervalo inclusivo. ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ trata los demás valores.",
            ],
            [
                "Experimente um valor no intervalo e outro fora dele.",
                "Try a value inside the range and another outside it.",
                "Prueba un valor dentro del intervalo y otro fuera.",
            ],
        ),
        "ΟΣΟ" | "ΓΙΑ" | "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" | "ΜΕΧΡΙΣ_ΟΤΟΥ" | "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ" => {
            (
                match name {
                    "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ" => [
                        "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ encerra o corpo de ΟΣΟ ou ΓΙΑ.",
                        "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ closes the body of ΟΣΟ or ΓΙΑ.",
                        "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ cierra el cuerpo de ΟΣΟ o ΓΙΑ.",
                    ],
                    "ΓΙΑ" => [
                        "ΓΙΑ percorre os valores de ΑΠΟ até ΜΕΧΡΙ, com passo opcional ΜΕ_ΒΗΜΑ.",
                        "ΓΙΑ visits values from ΑΠΟ to ΜΕΧΡΙ, with optional ΜΕ_ΒΗΜΑ.",
                        "ΓΙΑ recorre los valores de ΑΠΟ a ΜΕΧΡΙ, con paso opcional ΜΕ_ΒΗΜΑ.",
                    ],
                    "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" | "ΜΕΧΡΙΣ_ΟΤΟΥ" => [
                        "O bloco executa ao menos uma vez e termina quando ΜΕΧΡΙΣ_ΟΤΟΥ é verdadeiro.",
                        "The block runs at least once and ends when ΜΕΧΡΙΣ_ΟΤΟΥ is true.",
                        "El bloque se ejecuta al menos una vez y termina cuando ΜΕΧΡΙΣ_ΟΤΟΥ es verdadero.",
                    ],
                    _ => [
                        "ΟΣΟ testa a condição antes de repetir o bloco.",
                        "ΟΣΟ tests the condition before repeating the block.",
                        "ΟΣΟ prueba la condición antes de repetir el bloque.",
                    ],
                },
                [
                    "A condição ou os limites determinam quando a repetição termina.",
                    "The condition or bounds determine when repetition ends.",
                    "La condición o los límites determinan cuándo termina la repetición.",
                ],
                [
                    "Altere o limite ou a condição e conte as repetições.",
                    "Change the bound or condition and count the repetitions.",
                    "Cambia el límite o la condición y cuenta las repeticiones.",
                ],
            )
        }
        "ΚΑΛΕΣΕ" => (
            [
                "ΚΑΛΕΣΕ executa um procedimento com os argumentos informados.",
                "ΚΑΛΕΣΕ runs a procedure with the supplied arguments.",
                "ΚΑΛΕΣΕ ejecuta un procedimiento con los argumentos indicados.",
            ],
            [
                "Procedimentos copiam os argumentos para os parâmetros e devolvem alterações aos destinos que são variáveis.",
                "Procedures copy arguments into parameters and copy changes back to variable arguments.",
                "Los procedimientos copian los argumentos a los parámetros y devuelven los cambios a las variables.",
            ],
            [
                "Passe uma variável e observe seu valor após a chamada.",
                "Pass a variable and observe its value after the call.",
                "Pasa una variable y observa su valor después de la llamada.",
            ],
        ),
        _ if hint.topic == LearningTopic::Return => (
            [
                "A atribuição ao nome da função define seu resultado.",
                "Assignment to the function name sets its result.",
                "La asignación al nombre de la función define su resultado.",
            ],
            [
                "A função precisa atribuir um valor ao resultado antes de terminar. Chamadas recursivas têm seus próprios dados locais.",
                "The function must assign its result before ending. Recursive calls have their own local data.",
                "La función debe asignar su resultado antes de terminar. Las llamadas recursivas tienen datos locales propios.",
            ],
            [
                "Teste o caso base e um caso recursivo com entrada pequena.",
                "Test the base case and a recursive case with small input.",
                "Prueba el caso base y un caso recursivo con una entrada pequeña.",
            ],
        ),
        "ΓΡΑΨΕ" => (
            [
                "ΓΡΑΨΕ exibe os valores na saída e encerra a linha.",
                "ΓΡΑΨΕ displays values and ends the line.",
                "ΓΡΑΨΕ muestra los valores y termina la línea.",
            ],
            [
                "Expressões separadas por vírgulas são avaliadas antes da saída.",
                "Comma-separated expressions are evaluated before output.",
                "Las expresiones separadas por comas se evalúan antes de la salida.",
            ],
            [
                "Exiba um texto e o resultado de uma soma.",
                "Display text and the result of an addition.",
                "Muestra un texto y el resultado de una suma.",
            ],
        ),
        "ΔΙΑΒΑΣΕ" => (
            [
                "ΔΙΑΒΑΣΕ lê valores para as variáveis indicadas.",
                "ΔΙΑΒΑΣΕ reads values into the indicated variables.",
                "ΔΙΑΒΑΣΕ lee valores para las variables indicadas.",
            ],
            [
                "O tipo declarado determina como cada entrada é interpretada.",
                "The declared type determines how each input is interpreted.",
                "El tipo declarado determina cómo se interpreta cada entrada.",
            ],
            [
                "Leia um inteiro e depois exiba seu valor.",
                "Read an integer and then display its value.",
                "Lee un entero y después muestra su valor.",
            ],
        ),
        _ => return None,
    };
    Some((
        localize(explanation, language),
        localize(concept, language),
        localize(experiment, language),
    ))
}

// Add details for operations used in the selected expression.
pub(super) fn copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    let (explanation, mut concept, mut experiment) = base_copy(hint, language)?;
    if let Some(expression) = hint.expression.as_deref() {
        for (function, meaning) in [
            (
                "ΗΜ",
                ["seno em radianos", "sine in radians", "seno en radianes"],
            ),
            (
                "ΣΥΝ",
                [
                    "cosseno em radianos",
                    "cosine in radians",
                    "coseno en radianes",
                ],
            ),
            (
                "ΕΦ",
                [
                    "tangente em radianos",
                    "tangent in radians",
                    "tangente en radianes",
                ],
            ),
            ("Τ_Ρ", ["raiz quadrada", "square root", "raíz cuadrada"]),
            (
                "ΛΟΓ",
                [
                    "logaritmo natural",
                    "natural logarithm",
                    "logaritmo natural",
                ],
            ),
            (
                "Ε",
                [
                    "exponencial de base e",
                    "exponential with base e",
                    "exponencial de base e",
                ],
            ),
            (
                "Α_Μ",
                [
                    "parte inteira truncada em direção a zero",
                    "integer part truncated toward zero",
                    "parte entera truncada hacia cero",
                ],
            ),
            (
                "Α_Τ",
                ["valor absoluto", "absolute value", "valor absoluto"],
            ),
        ] {
            if has_function(expression, function) {
                concept.push_str(&format!(" {function}: {}.", localize(meaning, language)));
                let (first, second) = match function {
                    "ΛΟΓ" => (1, 2),
                    "Τ_Ρ" => (4, 9),
                    _ => (0, 1),
                };
                experiment = format!(
                    "{} {function}({first}) / {function}({second}).",
                    localize(
                        [
                            "Compare os resultados para argumentos diferentes em",
                            "Compare the results for different arguments in",
                            "Compara los resultados para argumentos distintos en",
                        ],
                        language
                    )
                );
            }
        }
        let masked = crate::languages::glossa::views::without_literals_and_comments(expression);
        let upper = masked.to_uppercase();
        let operators = [
            (
                "DIV",
                [
                    "DIV divide inteiros e descarta a parte fracionária.",
                    "DIV divides integers and discards the fractional part.",
                    "DIV divide enteros y descarta la parte fraccionaria.",
                ],
            ),
            (
                "MOD",
                [
                    "MOD produz o resto da divisão inteira.",
                    "MOD gives the remainder of integer division.",
                    "MOD produce el resto de la división entera.",
                ],
            ),
            (
                "ΚΑΙ",
                [
                    "ΚΑΙ exige que ambas as condições sejam verdadeiras.",
                    "ΚΑΙ requires both conditions to be true.",
                    "ΚΑΙ exige que ambas condiciones sean verdaderas.",
                ],
            ),
            (
                "Ή",
                [
                    "Ή é verdadeiro quando pelo menos uma condição é verdadeira.",
                    "Ή is true when at least one condition is true.",
                    "Ή es verdadero cuando al menos una condición es verdadera.",
                ],
            ),
            (
                "ΟΧΙ",
                [
                    "ΟΧΙ inverte um valor lógico.",
                    "ΟΧΙ negates a logical value.",
                    "ΟΧΙ invierte un valor lógico.",
                ],
            ),
        ];
        for (operator, meaning) in operators {
            if upper
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word == operator)
            {
                concept.push(' ');
                concept.push_str(&localize(meaning, language));
            }
        }
        for (operator, meaning) in [
            (
                "+",
                [
                    "+ soma valores numéricos.",
                    "+ adds numeric values.",
                    "+ suma valores numéricos.",
                ],
            ),
            (
                "-",
                [
                    "- subtrai ou indica um valor negativo.",
                    "- subtracts or indicates a negative value.",
                    "- resta o indica un valor negativo.",
                ],
            ),
            (
                "*",
                [
                    "* multiplica valores numéricos.",
                    "* multiplies numeric values.",
                    "* multiplica valores numéricos.",
                ],
            ),
            (
                "/",
                [
                    "/ realiza divisão numérica.",
                    "/ performs numeric division.",
                    "/ realiza división numérica.",
                ],
            ),
            (
                "^",
                [
                    "^ eleva uma base a uma potência.",
                    "^ raises a base to a power.",
                    "^ eleva una base a una potencia.",
                ],
            ),
        ] {
            if upper.contains(operator) {
                concept.push(' ');
                concept.push_str(&localize(meaning, language));
            }
        }
        let comparisons = [
            (
                "<>",
                [
                    "<> testa se os valores são diferentes.",
                    "<> tests whether values differ.",
                    "<> comprueba si los valores son distintos.",
                ],
            ),
            (
                "<=",
                [
                    "<= testa se o primeiro valor é menor ou igual.",
                    "<= tests whether the first value is less than or equal.",
                    "<= comprueba si el primer valor es menor o igual.",
                ],
            ),
            (
                ">=",
                [
                    ">= testa se o primeiro valor é maior ou igual.",
                    ">= tests whether the first value is greater than or equal.",
                    ">= comprueba si el primer valor es mayor o igual.",
                ],
            ),
            (
                "=",
                [
                    "= testa igualdade.",
                    "= tests equality.",
                    "= comprueba la igualdad.",
                ],
            ),
            (
                "<",
                [
                    "< testa se o primeiro valor é menor.",
                    "< tests whether the first value is less.",
                    "< comprueba si el primer valor es menor.",
                ],
            ),
            (
                ">",
                [
                    "> testa se o primeiro valor é maior.",
                    "> tests whether the first value is greater.",
                    "> comprueba si el primer valor es mayor.",
                ],
            ),
        ];
        let mut rest = upper.as_str();
        let mut seen = std::collections::HashSet::new();
        while !rest.is_empty() {
            if let Some((operator, meaning)) =
                comparisons.iter().find(|(op, _)| rest.starts_with(op))
            {
                if seen.insert(*operator) {
                    concept.push(' ');
                    concept.push_str(&localize(*meaning, language));
                }
                rest = &rest[operator.len()..];
            } else {
                rest = &rest[rest.chars().next().unwrap().len_utf8()..];
            }
        }
        if masked.contains('[') && masked.contains(']') {
            concept.push(' ');
            concept.push_str(&localize(
                [
                    "Os índices entre colchetes começam em 1.",
                    "Indices in brackets start at 1.",
                    "Los índices entre corchetes empiezan en 1.",
                ],
                language,
            ));
        }
    }
    Some((explanation, concept, experiment))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::learning::learning_hint;
    use crate::languages::model::Language;

    #[test]
    fn explains_declarations_assignments_and_operations_in_each_locale() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, a[N]\nΑΡΧΗ\nx <- Α_Μ (ΗΜ (1)) + 5 DIV 2\nΓΡΑΨΕ a[1], Τ_Ρ (4)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        for language in [
            UiLanguage::Portuguese,
            UiLanguage::English,
            UiLanguage::Spanish,
        ] {
            for line in [3, 5, 7, 8] {
                let hint = learning_hint(source, line, Language::Glossa);
                let (explanation, concept, experiment) = copy(&hint, language).unwrap();
                assert!(!explanation.is_empty() && !concept.is_empty() && !experiment.is_empty());
                if line == 7 {
                    assert!(
                        concept.contains("Α_Μ")
                            && concept.contains("ΗΜ")
                            && concept.contains("DIV")
                            && concept.contains('+'),
                        "{concept}"
                    );
                }
                if line == 8 {
                    assert!(concept.contains("Τ_Ρ"), "{concept}");
                }
            }
        }
        assert!(!has_function("'ΗΜ (1)' ! ΗΜ(2)", "ΗΜ"));
        assert!(!has_function("OTHER_ΗΜ (1)", "ΗΜ"));
    }

    #[test]
    fn explains_selection_and_loop_terminators() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΕΠΙΛΕΞΕ 1\nΠΕΡΙΠΤΩΣΗ 1\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ\nΟΣΟ ΑΛΗΘΗΣ ΕΠΑΝΑΛΑΒΕ\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        for (line, keyword) in [(6, "ΕΠΙΛΕΞΕ"), (8, "ΟΣΟ")] {
            let hint = learning_hint(source, line, Language::Glossa);
            for language in [
                UiLanguage::Portuguese,
                UiLanguage::English,
                UiLanguage::Spanish,
            ] {
                assert!(copy(&hint, language).unwrap().0.contains(keyword));
            }
        }
    }

    #[test]
    fn displays_array_bounds_parameter_types_and_return_type() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: m[N, 2]\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(x): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x[3]\nΑΡΧΗ\nF <- x[1]\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
        let matrix = learning_hint(source, 5, Language::Glossa);
        let rendered = super::super::copy::format_learning_symbol(
            &matrix.variables[0],
            Language::Glossa,
            UiLanguage::Portuguese,
            false,
        );
        assert!(rendered.contains("[1 até 3, 1 até 2]"), "{rendered}");
        let function = learning_hint(source, 8, Language::Glossa);
        let rendered = copy(&function, UiLanguage::Portuguese).unwrap().0;
        assert!(
            rendered.contains("ΑΚΕΡΑΙΕΣ")
                && rendered.contains("1 até 3")
                && rendered.contains("ΑΚΕΡΑΙΑ"),
            "{rendered}"
        );
    }

    #[test]
    fn explanations_cover_branches_and_function_results_in_each_locale() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΑΝ 1 = 1 ΤΟΤΕ\nΑΛΛΙΩΣ_ΑΝ 1 = 2 ΤΟΤΕ\nΑΛΛΙΩΣ\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(): ΑΚΕΡΑΙΑ\nΑΡΧΗ\nF <- 1\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
        for line in [3, 4, 5, 6, 8, 10] {
            let hint = learning_hint(source, line, Language::Glossa);
            let pt = copy(&hint, UiLanguage::Portuguese)
                .unwrap_or_else(|| panic!("line {line}: {hint:?}"));
            let en = copy(&hint, UiLanguage::English).unwrap();
            let es = copy(&hint, UiLanguage::Spanish).unwrap();
            assert!(
                !pt.0.is_empty() && pt.0 != en.0 && en.0 != es.0,
                "line {line}"
            );
        }
    }
}
