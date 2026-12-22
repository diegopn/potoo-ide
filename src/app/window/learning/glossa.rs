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

pub(super) fn copy(hint: &LearningHint, language: UiLanguage) -> Option<(String, String, String)> {
    if matches!(
        hint.topic,
        LearningTopic::Function | LearningTopic::Procedure
    ) {
        let name = hint.name.as_deref().unwrap_or("?");
        let params = hint
            .parameters
            .iter()
            .map(|p| p.name.as_str())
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
        let signature = format!("{name}({params})");
        return Some((
            format!("{signature} — {}", localize(description, language)),
            localize(concept, language),
            localize(experiment, language),
        ));
    }
    if let Some(expression) = hint.expression.as_deref() {
        let masked = crate::languages::glossa::views::without_literals_and_comments(expression);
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
                    "parte inteira, truncada em direção a zero",
                    "integer part, truncated toward zero",
                    "parte entera, truncada hacia cero",
                ],
            ),
            (
                "Α_Τ",
                ["valor absoluto", "absolute value", "valor absoluto"],
            ),
        ] {
            if masked
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word.to_uppercase() == function)
                && masked.to_uppercase().contains(&format!("{function}("))
            {
                return Some((
                    format!("{function}: {}.", localize(meaning, language)),
                    localize(
                        [
                            "A função matemática recebe um argumento numérico.",
                            "The mathematical function takes one numeric argument.",
                            "La función matemática recibe un argumento numérico.",
                        ],
                        language,
                    ),
                    localize(
                        [
                            "Altere o argumento e compare o resultado.",
                            "Change the argument and compare the result.",
                            "Cambia el argumento y compara el resultado.",
                        ],
                        language,
                    ),
                ));
            }
        }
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
        "ΑΛΛΙΩΣ_ΑΝ" | "ΑΛΛΙΩΣ" | "ΤΕΛΟΣ_ΑΝ" | "ΑΝ" => (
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
        "ΕΠΙΛΕΞΕ" | "ΠΕΡΙΠΤΩΣΗ" | "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ" => (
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::learning::learning_hint;
    use crate::languages::model::Language;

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
