use super::{
    LearningProblemKind, LearningProblemText, LearningSeverity, LearningTopic, learning_hint,
    learning_hint_with_runtime,
};
use crate::features::execution::{
    DiagnosticKind as ExecutionDiagnosticKind, ExecutionDiagnostic, ExecutionEvent,
};
use crate::languages::model::{Language, SourceDiagnosticKind};
use potoo_gportugol_interpreter::parse;

#[path = "../../../tests/learning/coverage_matrix_tests.rs"]
mod coverage_matrix_tests;

#[test]
fn new_languages_explain_the_selected_output_line() {
    let cases = [
        (
            Language::PseInt,
            crate::languages::pseint::examples::SAMPLE,
            4,
            "Ingrese notas",
        ),
        (
            Language::Sl,
            crate::languages::sl::examples::SAMPLE,
            12,
            "Ingrese una nota",
        ),
        (
            Language::ApCsp,
            crate::languages::ap_csp::examples::SAMPLE,
            2,
            "Missão: chegue ao ponto verde!",
        ),
    ];

    for (language, source, line, expected_expression) in cases {
        assert!(super::is_available(language), "{language:?}");
        let hint = learning_hint(source, line, language);
        assert_eq!(hint.topic, LearningTopic::Output, "{language:?}");
        assert!(
            hint.expression
                .as_deref()
                .is_some_and(|expression| expression.contains(expected_expression)),
            "{language:?}: {:?}",
            hint.expression
        );
    }
}

#[test]
fn new_languages_explain_selected_input_decision_and_loop_lines() {
    let pseint = crate::languages::pseint::examples::SAMPLE;
    assert_eq!(
        learning_hint(pseint, 5, Language::PseInt).topic,
        LearningTopic::Input
    );
    let loop_hint = learning_hint(pseint, 9, Language::PseInt);
    assert_eq!(loop_hint.topic, LearningTopic::Loop);
    assert_eq!(loop_hint.expression.as_deref(), Some("nota >= 0"));
    let decision_hint = learning_hint(pseint, 10, Language::PseInt);
    assert_eq!(decision_hint.topic, LearningTopic::Decision);
    assert_eq!(decision_hint.expression.as_deref(), Some("nota <= 10"));

    let sl = "programa ejemplo\nvar\nx: numerico\ninicio\nx = 1\nsi (x > 0) {\nimprimir(x)\n}\nfin";
    let sl_hint = learning_hint(sl, 6, Language::Sl);
    assert_eq!(sl_hint.topic, LearningTopic::Decision);
    assert_eq!(sl_hint.expression.as_deref(), Some("x > 0"));

    let ap_csp = "score ← 1\nIF (score > 0) {\n  DISPLAY(score)\n}";
    let ap_hint = learning_hint(ap_csp, 2, Language::ApCsp);
    assert_eq!(ap_hint.topic, LearningTopic::Decision);
    assert_eq!(ap_hint.expression.as_deref(), Some("score > 0"));
}

#[test]
fn new_languages_explain_selected_assignment_targets() {
    for (language, source, line, target, expression) in [
        (
            Language::PseInt,
            crate::languages::pseint::examples::SAMPLE,
            6,
            "suma",
            "0",
        ),
        (
            Language::Sl,
            "programa ejemplo\nvar\nx: numerico\ninicio\nx = 1\nfin",
            5,
            "x",
            "1",
        ),
        (Language::ApCsp, "score ← 1", 1, "score", "1"),
    ] {
        let hint = learning_hint(source, line, language);
        assert_eq!(hint.topic, LearningTopic::Assignment, "{language:?}");
        assert_eq!(hint.name.as_deref(), Some(target), "{language:?}");
        assert_eq!(hint.expression.as_deref(), Some(expression), "{language:?}");
    }
}

#[test]
fn pseint_learning_extracts_function_names_and_parameters() {
    let source = r#"Funcion resultado <- Factorial(numero)
    Si numero <= 1 Entonces
        resultado <- 1
    Sino
        resultado <- numero * Factorial(numero - 1)
    Fin Si
Fin Funcion

Algoritmo Recursion
    Escribir Factorial(5)
FinAlgoritmo
"#;
    let hint = learning_hint(source, 1, Language::PseInt);

    assert_eq!(hint.topic, LearningTopic::Function);
    assert_eq!(hint.name.as_deref(), Some("Factorial"));
    assert_eq!(hint.parameters.len(), 1);
    assert_eq!(hint.parameters[0].name, "numero");
}

#[test]
fn new_languages_learning_includes_declared_variable_names() {
    let pseint = learning_hint(
        crate::languages::pseint::examples::SAMPLE,
        2,
        Language::PseInt,
    );
    assert_eq!(pseint.topic, LearningTopic::Variable);
    assert_eq!(
        pseint
            .variables
            .iter()
            .map(|variable| variable.name.as_str())
            .collect::<Vec<_>>(),
        ["nota", "suma", "promedio"]
    );

    let sl = learning_hint(
        "programa ejemplo\nvar\nx: numerico\ninicio\nx = 1\nfin",
        3,
        Language::Sl,
    );
    assert_eq!(sl.topic, LearningTopic::Variable);
    assert_eq!(sl.variables[0].name, "x");
    assert_eq!(sl.variables[0].type_name, "numerico");
}

#[test]
fn pseint_learning_describes_dimension_array_declarations() {
    let source = "Algoritmo Arreglo\nDimension valores[3]\nFinAlgoritmo";
    let hint = learning_hint(source, 2, Language::PseInt);

    assert_eq!(hint.topic, LearningTopic::Variable);
    assert_eq!(hint.variables.len(), 1);
    assert_eq!(hint.variables[0].name, "valores");
    assert_eq!(hint.variables[0].dimensions.len(), 1);
    assert_eq!(hint.variables[0].dimensions[0].lower_bound, Some(1));
    assert_eq!(hint.variables[0].dimensions[0].upper_bound, Some(3));
}

#[test]
fn learning_hint_tracks_active_line_and_updated_condition() {
    let source = "algoritmo \"votacao\"\nvar\nidade: inteiro\ninicio\nescreva(\"idade?\")\nleia(idade)\nse idade >= 18 entao\nescreval(\"sim\")\nfimse\nfimalgoritmo";
    let decision = learning_hint(source, 7, Language::Visualg);
    assert_eq!(decision.topic, LearningTopic::Decision);
    assert_eq!(decision.expression.as_deref(), Some("idade >= 18"));
    assert_eq!(
        decision.experiment_expression.as_deref(),
        Some("idade >= 16")
    );
    let input = learning_hint(source, 6, Language::Visualg);
    assert_eq!(input.topic, LearningTopic::Input);

    let edited = source.replace("18", "16");
    let changed = learning_hint(&edited, 7, Language::Visualg);
    assert_eq!(changed.expression.as_deref(), Some("idade >= 16"));
    assert_eq!(
        changed.experiment_expression.as_deref(),
        Some("idade >= 14")
    );
}

#[test]
fn visualg_learning_marks_an_unclosed_multiline_expression_incomplete() {
    let source = "algoritmo \"expressao\"\ninicio\nescreval(1 +\n @\n 2\nfimalgoritmo";
    let expected = potoo_visualg_interpreter::parse(source)
        .expect_err("the invalid token is inside an unclosed multiline expression")
        .remove(0);
    let hint = learning_hint(source, expected.line, Language::Visualg);

    assert_eq!(hint.topic, LearningTopic::Unrecognized);
    assert!(hint.problems.iter().any(|problem| {
        problem.text == LearningProblemText::InterpreterDiagnostic
            && problem.line == expected.line
            && problem.column == expected.column
    }));
    assert!(hint.problems.iter().any(|problem| {
        problem.kind == LearningProblemKind::Analysis
            && problem.severity == LearningSeverity::Warning
            && problem.text == LearningProblemText::AnalysisIncomplete
    }));
}

#[test]
fn calango_learning_marks_an_ambiguous_expression_incomplete() {
    let source = "algoritmo analise;\nprincipal\nescreva(1 + @;\nfimPrincipal";
    let expected = potoo_calango_interpreter::parse(source)
        .expect_err("the invalid character is inside an unclosed expression")
        .remove(0);
    let hint = learning_hint(source, expected.line, Language::Calango);

    assert_eq!(hint.topic, LearningTopic::Unrecognized);
    assert!(hint.problems.iter().any(|problem| {
        problem.text == LearningProblemText::InterpreterDiagnostic
            && problem.line == expected.line
            && problem.column == expected.column
    }));
    assert!(hint.problems.iter().any(|problem| {
        problem.kind == LearningProblemKind::Analysis
            && problem.severity == LearningSeverity::Warning
            && problem.text == LearningProblemText::AnalysisIncomplete
    }));
}

#[test]
fn loop_condition_experiment_always_changes_a_zero_threshold() {
    for (condition, expected) in [("idade > 0", "idade > 2"), ("idade > (-1)", "idade > (-3)")] {
        let source = format!(
            "algoritmo \"aula\"\nvar\nidade: inteiro\ninicio\nenquanto {condition} faca\n idade <- idade - 1\nfimenquanto\nfimalgoritmo"
        );
        let loop_hint = learning_hint(&source, 5, Language::Visualg);

        assert_eq!(loop_hint.topic, LearningTopic::Loop);
        assert_eq!(loop_hint.expression.as_deref(), Some(condition));
        assert_eq!(loop_hint.experiment_expression.as_deref(), Some(expected));
        assert_ne!(loop_hint.expression, loop_hint.experiment_expression);
        assert!(
            !loop_hint
                .experiment_expression
                .as_deref()
                .expect("this condition has an integer literal")
                .contains("--")
        );
    }
}

#[test]
fn learning_hint_recognizes_output_loops_and_unclassified_lines() {
    assert_eq!(
        learning_hint(
            "algoritmo \"aula\"\ninicio\nescreval(1)\nfimalgoritmo",
            3,
            Language::Visualg
        )
        .topic,
        LearningTopic::Output
    );
    assert_eq!(
            learning_hint(
                "algoritmo \"aula\"\ninicio\nenquanto x < 3 faca\n escreval(x)\nfimenquanto\nfimalgoritmo",
                3,
                Language::Visualg
            )
            .topic,
            LearningTopic::Loop
        );
    assert_eq!(
        learning_hint(
            "programa {\n funcao inicio() {\n  escreva(1)\n }\n}",
            3,
            Language::Portugol
        )
        .topic,
        LearningTopic::Output
    );
    assert_eq!(
        learning_hint("fimse", 1, Language::Visualg).topic,
        LearningTopic::Unrecognized
    );
}

#[test]
fn learning_hint_uses_ast_for_all_supported_languages_and_keeps_unknown_lines_unknown() {
    let potigol = learning_hint("escreva \"Olá\"", 1, Language::Potigol);
    assert_eq!(potigol.topic, LearningTopic::Output);

    let calango = "algoritmo aula;\nprincipal\n  escreval(\"Olá\");\nfimPrincipal";
    assert_eq!(
        learning_hint(calango, 3, Language::Calango).topic,
        LearningTopic::Output
    );

    let mapler = "variaveis\n  x: inteiro;\ninicio\n  escrever \"Olá\";\nfim.";
    assert_eq!(
        learning_hint(mapler, 4, Language::Mapler).topic,
        LearningTopic::Output
    );

    let unknown = learning_hint("??", 1, Language::Potigol);
    assert_eq!(unknown.topic, LearningTopic::Unrecognized);
}

#[test]
fn learning_expression_stops_at_the_selected_semicolon_statement() {
    let cases = [
        (
            "algoritmo aula;\nprincipal\nescreva(\"a;b\"); escreva(\"depois\");\nfimPrincipal",
            3,
            Language::Calango,
            LearningTopic::Output,
            "\"a;b\"",
        ),
        (
            "algoritmo aula;\ninício\nimprima(\"a;b\"); imprima(\"depois\");\nfim",
            3,
            Language::GPortugol,
            LearningTopic::Output,
            "\"a;b\"",
        ),
        (
            "variaveis\n x: inteiro;\ninicio\nescrever \"a;b\"; escrever \"depois\";\nfim.",
            4,
            Language::Mapler,
            LearningTopic::Output,
            "\"a;b\"",
        ),
        (
            "algoritmo aula;\nprincipal\nx = 1; escreva(2);\nfimPrincipal",
            3,
            Language::Calango,
            LearningTopic::Assignment,
            "1",
        ),
    ];

    for (source, line, language, expected_topic, expected_expression) in cases {
        let hint = learning_hint(source, line, language);
        assert_eq!(hint.topic, expected_topic, "{language:?}: {source}");
        assert_eq!(
            hint.expression.as_deref(),
            Some(expected_expression),
            "{language:?}: {source}"
        );
    }
}

#[test]
fn blank_and_comment_lines_have_no_construct_or_problem_in_every_dialect() {
    let cases = [
        ("# comentário\n", Language::Potigol),
        ("// comentário\n", Language::Portugol),
        ("// comentário\n", Language::Visualg),
        ("// comentário\n", Language::GPortugol),
        ("// comentário\n", Language::Calango),
        ("// comentário\n", Language::Mapler),
    ];
    for (source, language) in cases {
        let hint = learning_hint(source, 1, language);
        assert_eq!(hint.topic, LearningTopic::Unrecognized, "{language:?}");
        assert!(hint.problems.is_empty(), "{language:?}: {source}");
        assert!(hint.call.is_none(), "{language:?}: {source}");
    }

    let incomplete_potigol_comment = learning_hint("# comentário", 1, Language::Potigol);
    assert!(
        !incomplete_potigol_comment.problems.is_empty(),
        "keep the Potigol parser's EOF diagnostic for an unterminated comment"
    );

    let malformed_source = "# comentário\r@\n";
    let expected = potoo_potigol_interpreter::parse(malformed_source)
        .expect_err("a standalone CR is an invalid comment terminator")
        .remove(0);
    let malformed = learning_hint(malformed_source, 1, Language::Potigol);
    assert!(
        malformed.problems.iter().any(|problem| {
            problem.kind == LearningProblemKind::Syntax
                && problem.line == expected.span.start.line
                && problem.column == expected.span.start.column
                && problem.message == expected.message
        }),
        "the learning panel must keep the parser's exact comment diagnostic"
    );
}

#[test]
fn learning_hint_recognizes_jerimum_calls_only_when_the_library_is_imported() {
    let imported = "use \"jerimum\"\ndesenhe_personagem(g: Graphics2D): Nada\n  g.setColor(Cor.VERDE.color)\nfim";
    let hint = learning_hint(imported, 3, Language::Potigol);
    assert_eq!(hint.topic, LearningTopic::LibraryCall);
    let call = hint
        .call
        .expect("the method call should be recovered from the AST");
    assert_eq!(call.receiver.as_deref(), Some("g"));
    assert_eq!(call.member, "setColor");
    assert_eq!(call.library.as_deref(), Some("jerimum"));
    assert_eq!(call.arguments, ["Cor.VERDE.color"]);

    let classic = learning_hint("g.setColor(Cor.VERDE.color)", 1, Language::Potigol);
    assert_eq!(classic.topic, LearningTopic::Call);
    assert_eq!(
        classic.call.and_then(|call| call.library),
        None,
        "a Jerimum API must not be inferred without its import"
    );

    let imported_but_untyped = "use \"jerimum\"\ng.setColor(Cor.VERDE.color)";
    let hint = learning_hint(imported_but_untyped, 2, Language::Potigol);
    assert_eq!(hint.topic, LearningTopic::Call);
    assert_eq!(hint.call.and_then(|call| call.library), None);
}

#[test]
fn learning_hint_recommends_import_for_known_jerimum_calls() {
    let cases = [
        (
            "def desenhe(g: Graphics2D): Nada\n  g.setColor(Cor.VERDE.color)\nfim",
            2,
        ),
        (
            "def desenhe(g: Graphics2D): Nada\n  g.fillRect(1, 2, 32, 32)\nfim",
            2,
        ),
        (
            "def desenhe(g: Graphics2D): Nada\n  g.drawString(\"Olá\", 1, 2)\nfim",
            2,
        ),
        ("jogo.iniciar(\"Jogo\", 320, 200, atualize, desenhe, 60)", 1),
        ("Desenho.incluir(1, desenhe_personagem)", 1),
    ];

    for (source, line) in cases {
        let hint = learning_hint(source, line, Language::Potigol);
        assert_eq!(hint.topic, LearningTopic::Call, "{source}");
        assert_eq!(
            hint.call.as_ref().and_then(|call| call.library.as_deref()),
            None,
            "missing-import advice must not claim the library is active: {source}"
        );
        assert!(
            hint.problems.iter().any(|problem| {
                problem.kind == LearningProblemKind::StaticAnalysis
                    && problem.severity == LearningSeverity::Warning
                    && problem.message.contains("biblioteca Jerimum")
                    && problem.message.contains("use \"jerimum\"")
            }),
            "a known Jerimum call without its import should explain the missing library: {source}; {:?}",
            hint.problems
        );
    }

    let untyped = learning_hint("g.setColor(Cor.VERDE.color)", 1, Language::Potigol);
    assert!(
        untyped
            .problems
            .iter()
            .all(|problem| !problem.message.contains("biblioteca Jerimum")),
        "an untyped method call must not be guessed to belong to Jerimum"
    );

    let unknown = learning_hint(
        "def desenhe(g: Graphics2D): Nada\n  g.mystery(1)\nfim",
        2,
        Language::Potigol,
    );
    assert!(
        unknown
            .problems
            .iter()
            .all(|problem| !problem.message.contains("biblioteca Jerimum")),
        "unknown members must not receive guessed library advice"
    );
}

#[test]
fn potigol_input_builtins_are_all_explained_as_input() {
    for name in [
        "leia_inteiro",
        "leia_real",
        "leia_numero",
        "leia_número",
        "leia_texto",
        "leia_caractere",
        "leia_logico",
        "leia_inteiros",
        "leia_reais",
        "leia_numeros",
        "leia_números",
        "leia_textos",
    ] {
        let source = format!("var valor := {name}()\n");
        let hint = learning_hint(&source, 1, Language::Potigol);
        assert_eq!(hint.topic, LearningTopic::Input, "{name}");
        assert_eq!(
            hint.call.as_ref().map(|call| call.member.as_str()),
            Some(name)
        );
    }
}

#[test]
fn output_hints_preserve_the_dialect_command_name() {
    let cases = [
        ("escreva \"Olá\"", 1, Language::Potigol, "escreva"),
        ("imprima \"Olá\"", 1, Language::Potigol, "imprima"),
        (
            "algoritmo \"aula\"\ninicio\nescreva(\"Olá\")\nfimalgoritmo",
            3,
            Language::Visualg,
            "escreva",
        ),
        (
            "algoritmo \"aula\"\ninicio\nescreval(\"Olá\")\nfimalgoritmo",
            3,
            Language::Visualg,
            "escreval",
        ),
        (
            "programa {\n funcao inicio() {\n escreva(\"Olá\")\n }\n}",
            3,
            Language::Portugol,
            "escreva",
        ),
        (
            "algoritmo aula;\ninício\n imprima(\"Olá\");\nfim",
            3,
            Language::GPortugol,
            "imprima",
        ),
        (
            "algoritmo aula;\nprincipal\n escreval(\"Olá\");\nfimPrincipal",
            3,
            Language::Calango,
            "escreval",
        ),
        (
            "variaveis\n x: inteiro;\ninicio\n escrever \"Olá\";\nfim.",
            4,
            Language::Mapler,
            "escrever",
        ),
    ];

    for (source, line, language, command) in cases {
        let hint = learning_hint(source, line, language);
        assert_eq!(hint.topic, LearningTopic::Output, "{language:?}: {source}");
        assert_eq!(
            hint.name.as_deref(),
            Some(command),
            "{language:?}: {source}"
        );
    }
}

#[test]
fn learning_hint_maps_dialect_specific_routine_and_array_facts() {
    let portugol = "programa {\n funcao vazio registrar(inteiro valor) {}\n funcao inicio() {\n  inteiro valores[3]\n }\n}";
    let routine = learning_hint(portugol, 2, Language::Portugol);
    assert_eq!(routine.topic, LearningTopic::Function);
    assert_eq!(routine.name.as_deref(), Some("registrar"));
    assert_eq!(routine.return_type.as_deref(), Some("vazio"));
    assert_eq!(routine.parameters[0].name, "valor");
    assert_eq!(routine.parameters[0].type_name, "inteiro");

    let visualg =
        "algoritmo \"analise\"\nvar\ndados: vetor[2..5] de inteiro\ninicio\nfimalgoritmo\n";
    let vector = learning_hint(visualg, 3, Language::Visualg);
    assert_eq!(vector.topic, LearningTopic::Variable);
    assert_eq!(vector.variables[0].name, "dados");
    assert_eq!(vector.variables[0].type_name, "inteiro");
    assert_eq!(vector.variables[0].dimensions[0].lower_bound, Some(2));
    assert_eq!(vector.variables[0].dimensions[0].upper_bound, Some(5));
}

#[test]
fn gportugol_learning_hint_identifies_constructs_and_symbols() {
    let source = "algoritmo aula;\n\
variáveis\n\
  idade: inteiro;\n\
  valores: matriz[3] de inteiros;\n\
fim-variáveis\n\
início\n\
  idade := 17;\n\
  idade := leia();\n\
  imprima(idade);\n\
  enquanto idade > 0 faça\n\
    idade := idade - 1;\n\
  fim-enquanto\n\
  se idade >= 18 então\n\
    imprima(\"maior\");\n\
  fim-se\n\
fim\n\
função soma(a: inteiro, b: real): real\n\
início\n\
  retorne a + b;\n\
fim";

    let variable = learning_hint(source, 3, Language::GPortugol);
    assert_eq!(variable.topic, LearningTopic::Variable);
    assert_eq!(variable.variables[0].name, "idade");
    assert_eq!(variable.variables[0].type_name, "inteiro");

    let vector = learning_hint(source, 4, Language::GPortugol);
    assert_eq!(vector.variables[0].dimensions[0].lower_bound, Some(0));
    assert_eq!(vector.variables[0].dimensions[0].upper_bound, Some(2));

    assert_eq!(
        learning_hint(source, 7, Language::GPortugol).topic,
        LearningTopic::Assignment
    );
    assert_eq!(
        learning_hint(source, 8, Language::GPortugol).topic,
        LearningTopic::Input
    );

    let output = learning_hint(source, 9, Language::GPortugol);
    assert_eq!(output.topic, LearningTopic::Output);
    assert_eq!(
        learning_hint(source, 10, Language::GPortugol).topic,
        LearningTopic::Loop
    );

    let decision = learning_hint(source, 13, Language::GPortugol);
    assert_eq!(decision.topic, LearningTopic::Decision);
    assert_eq!(decision.expression.as_deref(), Some("idade >= 18"));
    assert_eq!(
        decision.experiment_expression.as_deref(),
        Some("idade >= 16")
    );

    let function = learning_hint(source, 17, Language::GPortugol);
    assert_eq!(function.topic, LearningTopic::Function);
    assert_eq!(function.name.as_deref(), Some("soma"));
    assert_eq!(function.return_type.as_deref(), Some("real"));
    assert_eq!(function.parameters[0].name, "a");
    assert_eq!(function.parameters[0].type_name, "inteiro");
    assert_eq!(function.parameters[1].name, "b");
    assert_eq!(function.parameters[1].type_name, "real");

    let return_value = learning_hint(source, 19, Language::GPortugol);
    assert_eq!(return_value.topic, LearningTopic::Return);
    assert_eq!(return_value.return_type.as_deref(), Some("real"));
    assert_eq!(return_value.expression.as_deref(), Some("a + b"));
}

#[test]
fn gportugol_learning_hint_reports_syntax_errors_on_the_selected_line() {
    let source =
        "algoritmo aula;\ninício\n  se idade >= então\n    imprima(\"ok\");\n  fim-se\nfim";
    let hint = learning_hint(source, 3, Language::GPortugol);

    assert_eq!(hint.topic, LearningTopic::Unrecognized);
    assert!(hint.problems.iter().any(|problem| {
        problem.kind == LearningProblemKind::Syntax && problem.line == 3 && problem.column > 0
    }));
}

#[test]
fn gportugol_line_comment_with_bare_cr_does_not_hide_the_next_line_error() {
    let source = "algoritmo teste;\rinício\r// comentário\r/*\n@;\rimprima(1);\rfim";
    let expected = parse(source)
        .expect_err("the token after the line comment should be invalid")
        .remove(0);
    assert_eq!(expected.span.start.line, 5);
    assert_eq!(expected.span.start.column, 1);

    let hint = learning_hint(source, expected.span.start.line, Language::GPortugol);
    assert_eq!(hint.topic, LearningTopic::Unrecognized);
    assert!(
        hint.problems
            .iter()
            .any(|problem| problem.line == 5 && problem.column == 1),
        "the original lexical diagnostic must stay visible: {:?}",
        hint.problems
    );
}

#[test]
fn gportugol_multiline_character_literal_does_not_hide_the_following_error() {
    let source = "algoritmo teste;\ninício\nimprima('\n');\n@;\nimprima(1);\nfim";
    let expected = parse(source)
        .expect_err("the standalone invalid token should be diagnosed")
        .remove(0);
    assert_eq!(expected.span.start.line, 5);
    assert_eq!(expected.span.start.column, 1);

    let hint = learning_hint(source, expected.span.start.line, Language::GPortugol);
    assert_eq!(hint.topic, LearningTopic::Unrecognized);
    assert!(
        hint.problems.iter().any(|problem| {
            problem.line == expected.span.start.line && problem.column == expected.span.start.column
        }),
        "the original diagnostic must survive recovery: {:?}",
        hint.problems
    );
}

#[test]
fn gportugol_bom_keeps_first_line_diagnostics_aligned_during_recovery() {
    let source = "\u{feff}algoritmo teste; início imprima(1); @; imprima(2); fim";
    let expected = parse(source)
        .expect_err("the invalid token should be diagnosed")
        .remove(0);
    let hint = learning_hint(source, expected.span.start.line, Language::GPortugol);

    assert_eq!(expected.span.start.line, 1);
    assert_eq!(hint.topic, LearningTopic::Unrecognized);
    assert!(
        hint.problems.iter().any(|problem| {
            problem.line == expected.span.start.line && problem.column == expected.span.start.column
        }),
        "the BOM must not shift the original diagnostic: {:?}",
        hint.problems
    );
}

#[test]
fn learning_hint_reports_line_specific_syntax_and_possible_logic_problems() {
    let source =
        "programa {\n funcao inicio() {\n  se (verdadeiro) {\n   escreva(\"ok\")\n  }\n }\n}";
    let hint = learning_hint(source, 3, Language::Portugol);
    assert!(hint.problems.iter().any(|problem| {
        problem.kind == LearningProblemKind::PossibleLogic
            && problem.severity == LearningSeverity::Warning
            && problem.line == 3
    }));
    let incomplete = learning_hint("programa {\n funcao inicio( {\n}", 2, Language::Portugol);
    assert_eq!(incomplete.topic, LearningTopic::Unrecognized);
    assert_eq!(incomplete.name, None);
    assert!(incomplete.parameters.is_empty());
    assert!(
        incomplete
            .problems
            .iter()
            .any(|problem| problem.kind == LearningProblemKind::Syntax)
    );
}

#[test]
fn lexical_errors_stay_on_their_line_across_all_supported_dialects() {
    let cases = [
        ("escreva \"ok\"\n@\n", 2, Language::Potigol),
        ("use \"jerimum\"\nescreva \"ok\"\n@\n", 3, Language::Potigol),
        ("programa {\n @\n}", 2, Language::Portugol),
        (
            "algoritmo \"aula\"\ninicio\n@\nfimalgoritmo",
            3,
            Language::Visualg,
        ),
        ("algoritmo aula;\ninício\n@\nfim", 3, Language::GPortugol),
        (
            "algoritmo aula;\nprincipal\n@\nfimPrincipal",
            3,
            Language::Calango,
        ),
        (
            "variaveis\n x: inteiro;\ninicio\n@\nfim.",
            4,
            Language::Mapler,
        ),
    ];
    for (source, error_line, language) in cases {
        let error = learning_hint(source, error_line, language);
        assert_eq!(error.topic, LearningTopic::Unrecognized, "{language:?}");
        assert!(
            error
                .problems
                .iter()
                .any(|problem| problem.line == error_line),
            "{language:?}: {source}"
        );
        let valid = learning_hint(source, 1, language);
        assert!(
            valid.problems.is_empty(),
            "an error on another line leaked into {language:?}: {source}"
        );
    }
}

#[test]
fn portugol_learning_recovers_ast_facts_around_a_lexical_error() {
    let source = r#"programa {
 funcao inicio() {
  escreva("antes")
  @
  escreva("depois")
 }
}"#;

    let before = learning_hint(source, 3, Language::Portugol);
    assert_eq!(before.topic, LearningTopic::Output);
    assert!(before.problems.is_empty());

    let error = learning_hint(source, 4, Language::Portugol);
    assert_eq!(error.topic, LearningTopic::Unrecognized);
    assert!(error.problems.iter().any(|problem| {
        problem.kind == LearningProblemKind::Syntax && problem.line == 4 && problem.column == 3
    }));

    let after = learning_hint(source, 5, Language::Portugol);
    assert_eq!(after.topic, LearningTopic::Output);
    assert!(after.problems.is_empty());
}

#[test]
fn portugol_learning_recovers_ast_facts_around_a_syntax_error() {
    let source = r#"programa {
 funcao inicio() {
  escreva("antes")
  inteiro = 1
  escreva("depois")
 }
}"#;

    let before = learning_hint(source, 3, Language::Portugol);
    assert_eq!(before.topic, LearningTopic::Output);
    assert!(before.problems.is_empty());

    let error = learning_hint(source, 4, Language::Portugol);
    assert_eq!(error.topic, LearningTopic::Unrecognized);
    assert!(
        error
            .problems
            .iter()
            .any(|problem| { problem.kind == LearningProblemKind::Syntax && problem.line == 4 })
    );

    let after = learning_hint(source, 5, Language::Portugol);
    assert_eq!(after.topic, LearningTopic::Output);
    assert!(after.problems.is_empty());
}

#[test]
fn portugol_learning_marks_ambiguous_recovery_incomplete_without_ast_facts() {
    let source = "programa {\n funcao inicio() {\n  escreva(\n }\n}";
    let hint = learning_hint(source, 4, Language::Portugol);

    assert_eq!(hint.topic, LearningTopic::Unrecognized);
    assert!(hint.name.is_none());
    assert!(hint.variables.is_empty());
    assert!(hint.problems.iter().any(|problem| {
        problem.kind == LearningProblemKind::Analysis
            && problem.severity == LearningSeverity::Warning
    }));
}

#[test]
fn potigol_field_assignment_advice_uses_potigol_syntax_in_the_learning_panel() {
    let source = "use \"jerimum\"\njogo.titulo = \"teste\"\n";
    let error = learning_hint(source, 2, Language::Potigol);
    assert!(error.problems.iter().any(|problem| {
        problem.line == 2
            && problem.kind == LearningProblemKind::Syntax
            && problem.message.contains("usa ':='")
    }));

    let import_line = learning_hint(source, 1, Language::Potigol);
    assert!(import_line.problems.is_empty());
}

#[test]
fn shared_runtime_diagnostics_are_shown_only_on_their_selected_source_line() {
    let fixtures = [
        ("Portugol Studio 2.0", Language::Portugol),
        ("G-Portugol", Language::GPortugol),
        ("Mapler", Language::Mapler),
        ("VisuAlg", Language::Visualg),
        ("Calango", Language::Calango),
        ("Potigol Classic", Language::Potigol),
        ("Potigol Jerimum", Language::Potigol),
    ];
    let diagnostics = [ExecutionDiagnostic {
        kind: ExecutionDiagnosticKind::Runtime,
        message: "índice fora dos limites".to_owned(),
        location: Some((2, 4)),
    }];
    let source = "linha anterior\nlinha atual";

    for (fixture, language) in fixtures {
        let selected = learning_hint_with_runtime(source, 2, language, &diagnostics);
        let other_line = learning_hint_with_runtime(source, 1, language, &diagnostics);
        assert!(
            selected.problems.iter().any(|problem| {
                problem.kind == LearningProblemKind::Runtime
                    && problem.message == "índice fora dos limites"
                    && problem.line == 2
                    && problem.column == 4
                    && problem.suggestion.is_none()
            }),
            "{fixture} lost or guessed advice for the runtime diagnostic: {:?}",
            selected.problems
        );
        assert!(
            !other_line
                .problems
                .iter()
                .any(|problem| problem.kind == LearningProblemKind::Runtime),
            "{fixture} leaked the runtime diagnostic to another line"
        );
    }
}

#[test]
fn reports_only_proven_constant_indexes_outside_declared_bounds() {
    let portugol = "programa {\n funcao inicio() {\n  inteiro valores[3]\n  escreva(valores[3])\n  escreva(valores[2])\n }\n}";
    let out_of_range = learning_hint(portugol, 4, Language::Portugol);
    let declaration = learning_hint(portugol, 3, Language::Portugol);
    let valid = learning_hint(portugol, 5, Language::Portugol);
    assert!(out_of_range.problems.iter().any(|problem| {
        problem.kind == LearningProblemKind::Logic
            && problem.severity == LearningSeverity::Error
            && problem.suggestion.as_deref() == Some("Use um índice entre 0 e 2 em `valores`.")
    }));
    assert!(
        !valid
            .problems
            .iter()
            .any(|problem| problem.kind == LearningProblemKind::Logic)
    );
    assert!(
        !declaration
            .problems
            .iter()
            .any(|problem| problem.kind == LearningProblemKind::Logic)
    );

    let visualg = "algoritmo \"analise\"\nvar\ndados: vetor[2..5] de inteiro\ninicio\n  escreva(dados[1])\nfimalgoritmo\n";
    let visualg_index = learning_hint(visualg, 5, Language::Visualg);
    assert!(
        visualg_index
            .problems
            .iter()
            .any(|problem| problem.kind == LearningProblemKind::Logic)
    );

    let commented_index = "programa {\n funcao inicio() {\n  inteiro valores[3]\n  escreva(valores[2] /* valores[3] */)\n }\n}";
    let commented_index = learning_hint(commented_index, 4, Language::Portugol);
    assert!(
        !commented_index
            .problems
            .iter()
            .any(|problem| problem.kind == LearningProblemKind::Logic),
        "indexes inside block comments must not produce learning problems"
    );
}

#[test]
fn constant_index_analysis_stays_with_the_selected_semicolon_statement() {
    let source = "algoritmo aula;\nprincipal\ninteiro valores[3];\nvalores[0] = 1; escreval(valores[3]);\nfimPrincipal";
    let hint = learning_hint(source, 4, Language::Calango);

    assert_eq!(hint.topic, LearningTopic::Assignment);
    assert_eq!(hint.expression.as_deref(), Some("1"));
    assert!(
        hint.problems.iter().all(|problem| {
            !matches!(
                &problem.text,
                LearningProblemText::ConstantIndex { index: 3, .. }
            )
        }),
        "an out-of-range access in a later statement must not be attributed to the selected assignment: {:?}",
        hint.problems
    );
}

#[test]
fn parser_syntax_diagnostics_are_preserved_for_supported_fixture_modes() {
    let cases = [
        (
            "Portugol Studio 2.0",
            Language::Portugol,
            "programa {\n funcao inicio() {\n  inteiro = 1\n  escreva(\"depois\")\n }\n}",
            3,
        ),
        (
            "G-Portugol",
            Language::GPortugol,
            "algoritmo erro;\ninício\n  imprima(1 + );\n  imprima(2);\nfim",
            3,
        ),
        (
            "Mapler",
            Language::Mapler,
            "variaveis\ninicio\nescrever 1 + ;\nescrever \"depois\";\nfim.",
            3,
        ),
        (
            "VisuAlg",
            Language::Visualg,
            "algoritmo \"erro\"\ninicio\nescreval(1 + )\nescreval(2)\nfimalgoritmo",
            3,
        ),
        (
            "Calango",
            Language::Calango,
            "algoritmo erro;\nprincipal\nescreval(1 + );\nescreval(2);\nfimPrincipal",
            3,
        ),
        (
            "Potigol Classic",
            Language::Potigol,
            "escreva\nescreva 2",
            1,
        ),
        (
            "Potigol Jerimum",
            Language::Potigol,
            "use \"jerimum\"\nescreva\nescreva 2",
            2,
        ),
    ];

    for (fixture, language, source, error_line) in cases {
        let diagnostics = (language.profile().diagnostics)(source);
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.kind == SourceDiagnosticKind::Syntax && diagnostic.line == error_line
            }),
            "{fixture} did not report a parser syntax diagnostic on line {error_line}: {diagnostics:?}"
        );
        let hint = learning_hint(source, error_line, language);
        assert_eq!(hint.topic, LearningTopic::Unrecognized, "{fixture}");
        assert!(
            hint.problems.iter().any(|problem| {
                problem.kind == LearningProblemKind::Syntax && problem.line == error_line
            }),
            "{fixture} did not preserve its selected-line syntax diagnostic: {:?}",
            hint.problems
        );
    }
}

#[test]
fn real_type_diagnostics_reach_learning_for_profiles_that_report_types() {
    let cases = [
        (
            "Portugol Studio 2.0",
            Language::Portugol,
            "programa {\n funcao inicio() {\n  se (falso) { funcao_inexistente() }\n }\n}",
        ),
        (
            "G-Portugol",
            Language::GPortugol,
            "algoritmo erro;\ninício\n  imprima(nao_existe);\nfim",
        ),
        (
            "Mapler",
            Language::Mapler,
            "variaveis valor: real;\ninicio\nvalor <- 2 + 2;\nfim.",
        ),
        (
            "Calango",
            Language::Calango,
            "algoritmo erro;\nprincipal\ncaracter c;\nleia(c);\nfimPrincipal",
        ),
        (
            "Potigol Classic",
            Language::Potigol,
            "valor = 1 + verdadeiro",
        ),
        (
            "Potigol Jerimum",
            Language::Potigol,
            "use \"jerimum\"\nvalor = 1 + verdadeiro",
        ),
    ];

    for (fixture, language, source) in cases {
        let program =
            crate::features::execution::start(source.to_owned(), language, None, None, false);
        let diagnostics = loop {
            match program
                .events
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap_or_else(|error| panic!("{fixture} type-check execution: {error}"))
            {
                ExecutionEvent::Finished { result, .. } => {
                    break match result {
                        Err(diagnostics) => diagnostics,
                        Ok(()) => {
                            panic!("{fixture} fixture unexpectedly executed without diagnostics")
                        }
                    };
                }
                _ => {}
            }
        };
        let diagnostic = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.kind == ExecutionDiagnosticKind::Type)
            .unwrap_or_else(|| {
                panic!("{fixture} fixture did not produce a real type diagnostic: {diagnostics:?}")
            });
        let hint = learning_hint_with_runtime(
            source,
            diagnostic.location.expect("expected diagnostic location").0,
            language,
            &diagnostics,
        );
        assert!(
            hint.problems.iter().any(|problem| {
                problem.kind == LearningProblemKind::Type
                    && problem.line == diagnostic.location.expect("expected diagnostic location").0
            }),
            "{fixture} lost its parser/checker type diagnostic: {:?}",
            hint.problems
        );
        let problem = hint
            .problems
            .iter()
            .find(|problem| {
                problem.kind == LearningProblemKind::Type
                    && problem.text == LearningProblemText::InterpreterDiagnostic
                    && problem.line == diagnostic.location.expect("expected diagnostic location").0
                    && problem.column
                        == diagnostic.location.expect("expected diagnostic location").1
            })
            .unwrap_or_else(|| panic!("{fixture} changed the original type diagnostic location"));
        assert_eq!(problem.message, diagnostic.message, "{fixture}");
        assert_eq!(problem.suggestion, None, "{fixture}");
    }

    let visualg_diagnostics = (Language::Visualg.profile().diagnostics)(
        "algoritmo \"tipo\"\ninicio\nescreval(1 + verdadeiro)\nfimalgoritmo",
    );
    assert!(
        visualg_diagnostics
            .iter()
            .all(|diagnostic| diagnostic.kind != SourceDiagnosticKind::Type)
    );
}

#[test]
fn pseudolanguage_learning_explains_conditions_and_outputs() {
    let cases = [
        (
            Language::Glossa,
            "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΑΝ x > 0 ΤΟΤΕ\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            5,
            6,
        ),
        (
            Language::Cambridge,
            "DECLARE x : INTEGER\nIF x > 0 THEN\nOUTPUT x\nENDIF",
            2,
            3,
        ),
        (
            Language::AlgoBox,
            "VARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nSI (x > 0) ALORS\nDEBUT_SI\nAFFICHER x\nFIN_SI\nFIN_ALGORITHME",
            4,
            6,
        ),
        (
            Language::Lse,
            "10 X <- 1\n20 SI X > 0 ALORS ALLER EN 40\n30 AFFICHER X\n40 TERMINER",
            2,
            3,
        ),
    ];
    for (language, source, decision_line, output_line) in cases {
        let decision = learning_hint(source, decision_line, language);
        assert_eq!(decision.topic, LearningTopic::Decision, "{language:?}");
        assert_eq!(
            decision.expression.as_deref(),
            Some("x > 0").map(|value| if language == Language::Lse {
                "X > 0"
            } else {
                value
            }),
            "{language:?}"
        );
        let output = learning_hint(source, output_line, language);
        assert_eq!(output.topic, LearningTopic::Output, "{language:?}");
        assert!(output.expression.is_some(), "{language:?}");
    }
}

#[test]
fn pseudolanguage_declarations_preserve_names_and_types() {
    let cases = [
        (
            Language::Glossa,
            "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, y\nΑΡΧΗ\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            3,
            "ΑΚΕΡΑΙΕΣ",
            2,
        ),
        (
            Language::Cambridge,
            "DECLARE x : INTEGER\nOUTPUT x",
            1,
            "INTEGER",
            1,
        ),
        (
            Language::AlgoBox,
            "VARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nAFFICHER x\nFIN_ALGORITHME",
            2,
            "NOMBRE",
            1,
        ),
        (Language::Lse, "10 CHAINE x\n20 AFFICHER x", 1, "CHAINE", 1),
    ];
    for (language, source, line, kind, count) in cases {
        let hint = learning_hint(source, line, language);
        assert_eq!(hint.topic, LearningTopic::Variable, "{language:?}");
        assert_eq!(hint.variables.len(), count, "{language:?}");
        assert_eq!(hint.variables[0].type_name, kind, "{language:?}");
        assert_eq!(hint.variables[0].name, "x", "{language:?}");
    }
}

#[test]
fn pseudolanguage_loop_headers_distinguish_conditions_from_bounds() {
    let cases = [
        (
            Language::Glossa,
            "ΠΡΟΓΡΑΜΜΑ Test\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΟΣΟ x < 3 ΕΠΑΝΑΛΑΒΕ\nx <- x + 1\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            5,
            Some("x < 3"),
        ),
        (
            Language::Cambridge,
            "DECLARE x : INTEGER\nWHILE x < 3\nx <- x + 1\nENDWHILE",
            2,
            Some("x < 3"),
        ),
        (
            Language::AlgoBox,
            "VARIABLES\nx EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\nTANT_QUE (x < 3) FAIRE\nDEBUT_TANT_QUE\nx PREND_LA_VALEUR x + 1\nFIN_TANT_QUE\nFIN_ALGORITHME",
            4,
            Some("x < 3"),
        ),
        (
            Language::Lse,
            "10 X <- 1\n20 FAIRE 40 POUR X <- 1 JUSQUA 3\n30 AFFICHER X\n40 X <- X",
            2,
            None,
        ),
    ];
    for (language, source, line, condition) in cases {
        let hint = learning_hint(source, line, language);
        assert_eq!(hint.topic, LearningTopic::Loop, "{language:?}");
        assert_eq!(hint.expression.as_deref(), condition, "{language:?}");
    }
}

#[test]
fn pseudolanguage_routines_preserve_parameter_modes() {
    let source = "DECLARE total : INTEGER\nPROCEDURE Increment(BYREF amount : INTEGER)\namount <- amount + 1\nENDPROCEDURE\nFUNCTION Double(BYVAL n : INTEGER) RETURNS INTEGER\nRETURN n * 2\nENDFUNCTION";
    let procedure = learning_hint(source, 2, Language::Cambridge);
    assert_eq!(procedure.topic, LearningTopic::Procedure);
    assert_eq!(procedure.name.as_deref(), Some("Increment"));
    assert!(procedure.parameters[0].by_reference);
    let function = learning_hint(source, 5, Language::Cambridge);
    assert_eq!(function.topic, LearningTopic::Function);
    assert_eq!(function.return_type.as_deref(), Some("INTEGER"));
    assert!(!function.parameters[0].by_reference);
}

#[test]
fn glossa_learning_extracts_conditions_and_output_from_continuations() {
    let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ:α\nΑΡΧΗ\nΑΝ(α > 0)\n& ΤΟΤΕ\nΓΡΑΨΕ α,\n& 2\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    for line in [5, 6] {
        let hint = learning_hint(source, line, Language::Glossa);
        assert_eq!(hint.topic, LearningTopic::Decision);
        assert_eq!(hint.expression.as_deref(), Some("α > 0"));
    }
    for line in [7, 8] {
        let hint = learning_hint(source, line, Language::Glossa);
        assert_eq!(hint.topic, LearningTopic::Output);
        assert!(hint.expression.as_deref().unwrap().contains("2"));
    }
}

#[test]
fn glossa_learning_preserves_separate_parenthesized_conditions() {
    let source =
        "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΑΝ (ΑΛΗΘΗΣ) ΚΑΙ (ΨΕΥΔΗΣ) ΤΟΤΕ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
    let hint = learning_hint(source, 3, Language::Glossa);
    assert_eq!(hint.expression.as_deref(), Some("(ΑΛΗΘΗΣ) ΚΑΙ (ΨΕΥΔΗΣ)"));
}
