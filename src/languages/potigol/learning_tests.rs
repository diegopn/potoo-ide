use super::*;

fn analyze_source_line(
    source: &str,
    line: usize,
) -> (Option<SourceLineAnalysis>, Vec<SourceDiagnostic>) {
    match profile_adapter(source, line, &|| false) {
        SourceLineAnalysisOutcome::Complete {
            analysis,
            diagnostics,
        } => (analysis, diagnostics),
        outcome => panic!("Potigol analysis did not complete: {outcome:?}"),
    }
}

#[test]
fn potigol_match_guards_comprehensions_and_lambda_bodies_are_analyzed() {
    let source = concat!(
        "# comentário com [ ]\n",
        "resultado = escolha -3\n",
        "  caso n se n > 0 =>\n",
        "    escreva \"positivo: {n}\"\n",
        "    n\n",
        "  caso _ => 0\n",
        "fim\n",
        "quadrados = para i de 1 até 4 gere\n",
        "  i * i\n",
        "fim\n",
        "dobro = x =>\n",
        "  y = x + 1\n",
        "  y\n",
        "escreva dobro(2)\n",
    );
    let program = potoo_potigol_interpreter::parse(source).expect("valid Potigol source");
    assert!(potoo_potigol_interpreter::check(&program).is_ok());
    for (line, construct, name) in [
        (2, SourceConstruct::Decision, Some("escolha")),
        (3, SourceConstruct::Decision, Some("caso")),
        (4, SourceConstruct::Output, Some("escreva")),
        (6, SourceConstruct::Decision, Some("caso")),
        (8, SourceConstruct::Loop, Some("gere")),
        (12, SourceConstruct::VariableDeclaration, None),
    ] {
        let (analysis, diagnostics) = analyze_source_line(source, line);
        assert!(diagnostics.is_empty(), "line {line}: {diagnostics:?}");
        let analysis = analysis.unwrap_or_else(|| panic!("missing analysis at line {line}"));
        assert_eq!(analysis.construct, construct, "line {line}");
        assert_eq!(analysis.name.as_deref(), name, "line {line}");
    }
    assert!(analyze_source_line(source, 1).0.is_none());
    let imported = format!("use \"jerimum\"\n{source}");
    assert_eq!(
        analyze_source_line(&imported, 4).0.unwrap().construct,
        SourceConstruct::Decision
    );
    assert_eq!(
        analyze_source_line(&imported, 5).0.unwrap().construct,
        SourceConstruct::Output
    );
}

#[test]
fn potigol_structure_copy_is_available_in_all_locales() {
    use crate::features::learning::{LearningHint, LearningTopic};
    use crate::localization::UiLanguage;
    let mut hint = LearningHint {
        line: 1,
        column: 1,
        language: crate::languages::model::Language::Potigol,
        topic: LearningTopic::Decision,
        output_line_break: None,
        name: Some("caso".to_owned()),
        return_type: None,
        target: None,
        parameters: Vec::new(),
        variables: Vec::new(),
        expression: None,
        experiment_expression: None,
        call: None,
        problems: Vec::new(),
    };
    let copy = crate::languages::potigol::PROFILE
        .teaching
        .specialized_copy
        .unwrap();
    for locale in UiLanguage::ALL {
        for (topic, name) in [
            (LearningTopic::Decision, "caso"),
            (LearningTopic::Loop, "gere"),
        ] {
            hint.topic = topic;
            hint.name = Some(name.to_owned());
            let (description, concept, experiment) = copy(&hint, locale).unwrap();
            for text in [description, concept, experiment] {
                assert!(
                    !text.is_empty() && !text.contains("Translation unavailable"),
                    "{locale:?}"
                );
            }
        }
    }
}
