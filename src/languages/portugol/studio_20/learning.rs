use std::collections::{HashMap, HashSet};

use crate::features::source::{
    RecoveryStatus, read_identifier, read_integer, recover_parse, skip_spaces,
    skip_to_top_level_comma,
};
use crate::languages::{
    array_bounds::insert_unique_bounds,
    model::{
        SourceConstruct, SourceDiagnostic, SourceDiagnosticKind, SourceDimension,
        SourceLineAnalysis, SourceLineAnalysisOutcome, SourceSymbol,
    },
};

use potoo_portugol_interpreter::{Diagnostic, DiagnosticKind, ast::*, parse};

/// Parses source with the interpreter AST and describes the construct at `one_based_line`.
pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    if one_based_line == 0 || one_based_line > source.lines().count() {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }

    let recovered = PreparedProgram::new(source, is_cancelled);
    recovered.analyze(source, one_based_line)
}

/// One recovered program can serve several selected lines of the same revision.
pub(crate) struct PreparedProgram {
    recovered: crate::features::source::RecoveryOutcome<Program, Diagnostic>,
}

impl PreparedProgram {
    pub(crate) fn new(source: &str, is_cancelled: &dyn Fn() -> bool) -> Self {
        let recovered = recover_parse(
            source,
            parse,
            |diagnostic: &Diagnostic| (diagnostic.line, diagnostic.column),
            crate::languages::portugol::studio_20::syntax_analysis::views::mask_diagnostic_statement,
            is_cancelled,
        );
        Self { recovered }
    }

    pub(crate) fn analyze(&self, source: &str, one_based_line: usize) -> SourceLineAnalysisOutcome {
        let recovered = &self.recovered;
        if one_based_line == 0 || one_based_line > source.lines().count() {
            return SourceLineAnalysisOutcome::Complete {
                analysis: None,
                diagnostics: Vec::new(),
            };
        }
        let diagnostics = recovered
            .diagnostics
            .iter()
            .cloned()
            .map(to_source_diagnostic)
            .collect::<Vec<_>>();

        match recovered.status {
            RecoveryStatus::Cancelled => SourceLineAnalysisOutcome::Cancelled,
            RecoveryStatus::Stalled | RecoveryStatus::LimitReached => {
                SourceLineAnalysisOutcome::Incomplete { diagnostics }
            }
            RecoveryStatus::Complete => {
                let Some(program) = recovered.program.as_ref() else {
                    return SourceLineAnalysisOutcome::Incomplete { diagnostics };
                };
                let analysis = if diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.line == one_based_line)
                {
                    None
                } else if source
                    .lines()
                    .nth(one_based_line - 1)
                    .is_some_and(|line| line.trim_start().starts_with("programa"))
                {
                    Some(SourceLineAnalysis {
                        line: one_based_line,
                        column: 1,
                        construct: SourceConstruct::Program,
                        name: None,
                        return_type: None,
                        parameters: Vec::new(),
                        variables: Vec::new(),
                        call: None,
                    })
                } else {
                    analyze_program_line(program, source, one_based_line)
                };
                SourceLineAnalysisOutcome::Complete {
                    analysis,
                    diagnostics,
                }
            }
        }
    }
}

fn to_source_diagnostic(diagnostic: Diagnostic) -> SourceDiagnostic {
    let kind = match diagnostic.kind {
        DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
        DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
        DiagnosticKind::Type => SourceDiagnosticKind::Type,
        DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
    };
    SourceDiagnostic::at_line(kind, diagnostic.message, diagnostic.line, diagnostic.column)
}

fn analyze_program_line(
    program: &Program,
    source: &str,
    line: usize,
) -> Option<SourceLineAnalysis> {
    if let Some(function) = program
        .functions
        .iter()
        .find(|function| function.line == line)
    {
        return Some(analyze_function(function));
    }

    let mut analysis = None;
    for function in &program.functions {
        if let Some(mut found) = analyze_statement(&function.body, line) {
            if found.construct == SourceConstruct::Return {
                found.return_type = Some(function.return_type.map_or_else(
                    || "vazio".to_owned(),
                    |data_type| type_name(data_type).to_owned(),
                ));
            }
            analysis = Some(found);
            break;
        }
    }
    let mut analysis = analysis.or_else(|| analyze_statements(&program.statements, line))?;
    if let Some(call) = analysis.call.as_mut() {
        call.library = call.receiver.as_deref().and_then(|receiver| {
            program
                .libraries
                .iter()
                .find(|library| {
                    library.name == receiver || library.alias.as_deref() == Some(receiver)
                })
                .map(|library| library.name.clone())
        });
        let parsed = crate::features::learning::source_call(
            source,
            analysis.line,
            analysis.column,
            call.receiver.clone(),
            call.member.clone(),
            call.library.clone(),
        );
        *call = parsed;
    }
    Some(analysis)
}

fn analyze_function(function: &Function) -> SourceLineAnalysis {
    SourceLineAnalysis {
        line: function.line,
        column: function.column,
        construct: SourceConstruct::Function,
        name: Some(function.name.clone()),
        return_type: Some(function.return_type.map_or_else(
            || "vazio".to_owned(),
            |data_type| type_name(data_type).to_owned(),
        )),
        parameters: function
            .parameters
            .iter()
            .map(|parameter| SourceSymbol {
                name: parameter.name.clone(),
                type_name: type_name(parameter.ty).to_owned(),
                is_constant: false,
                by_reference: parameter.by_reference,
                dimensions: (0..parameter.dimensions)
                    .map(|_| SourceDimension {
                        lower_bound: None,
                        upper_bound: None,
                    })
                    .collect(),
                initializer: None,
            })
            .collect(),
        variables: Vec::new(),
        call: None,
    }
}

fn analyze_statements(statements: &[Statement], line: usize) -> Option<SourceLineAnalysis> {
    statements
        .iter()
        .find_map(|statement| analyze_statement(statement, line))
}

fn analyze_statement(statement: &Statement, line: usize) -> Option<SourceLineAnalysis> {
    // A block's opening brace can be on a line of its own or share a line
    // with its first statement. Select the contained statement when present.
    if let StatementKind::Block(statements) = &statement.kind {
        return analyze_statements(statements, line);
    }
    if statement.line == line {
        if let StatementKind::Variables(variables) = &statement.kind {
            return Some(SourceLineAnalysis {
                line,
                column: statement.column,
                construct: SourceConstruct::VariableDeclaration,
                name: None,
                return_type: None,
                parameters: Vec::new(),
                variables: variables.iter().map(source_variable).collect(),
                call: None,
            });
        }

        let construct = match &statement.kind {
            StatementKind::Expression(expression) => expression_construct(expression),
            StatementKind::If { .. } | StatementKind::Switch { .. } => SourceConstruct::Decision,
            StatementKind::While { .. }
            | StatementKind::DoWhile { .. }
            | StatementKind::For { .. } => SourceConstruct::Loop,
            StatementKind::Return(_) => SourceConstruct::Return,
            _ => SourceConstruct::Other,
        };
        return Some(SourceLineAnalysis {
            line,
            column: statement.column,
            construct,
            name: match &statement.kind {
                StatementKind::Expression(expression)
                    if matches!(construct, SourceConstruct::Input | SourceConstruct::Output) =>
                {
                    expression_command(expression)
                }
                StatementKind::Expression(Expression {
                    kind: ExpressionKind::Assign { target, .. },
                    ..
                }) => expression_name(target),
                StatementKind::If { .. } => Some("se".to_owned()),
                StatementKind::Switch { .. } => Some("escolha".to_owned()),
                StatementKind::While { .. } => Some("enquanto".to_owned()),
                StatementKind::DoWhile { .. } => Some("faca".to_owned()),
                StatementKind::For { .. } => Some("para".to_owned()),
                _ => None,
            },
            return_type: None,
            parameters: Vec::new(),
            variables: Vec::new(),
            call: match &statement.kind {
                StatementKind::Expression(Expression {
                    kind: ExpressionKind::Call { callee, .. },
                    ..
                }) if matches!(
                    construct,
                    SourceConstruct::Call | SourceConstruct::MethodCall
                ) =>
                {
                    match &callee.kind {
                        ExpressionKind::Variable(name) => {
                            Some(crate::languages::model::SourceCall {
                                receiver: None,
                                member: name.clone(),
                                arguments: Vec::new(),
                                library: None,
                            })
                        }
                        ExpressionKind::Member { target, name } => {
                            expression_name(target).map(|receiver| {
                                crate::languages::model::SourceCall {
                                    receiver: Some(receiver),
                                    member: name.clone(),
                                    arguments: Vec::new(),
                                    library: None,
                                }
                            })
                        }
                        _ => None,
                    }
                }
                _ => None,
            },
        });
    }

    match &statement.kind {
        StatementKind::Block(statements) => analyze_statements(statements, line),
        StatementKind::If {
            then_branch,
            else_branch,
            ..
        } => analyze_statement(then_branch, line).or_else(|| {
            else_branch
                .as_deref()
                .and_then(|branch| analyze_statement(branch, line))
        }),
        StatementKind::While { body, .. } | StatementKind::DoWhile { body, .. } => {
            analyze_statement(body, line)
        }
        StatementKind::For {
            initializer, body, ..
        } => initializer
            .as_deref()
            .and_then(|statement| analyze_statement(statement, line))
            .or_else(|| analyze_statement(body, line)),
        StatementKind::Switch { cases, .. } => cases
            .iter()
            .find_map(|case| analyze_statements(&case.body, line)),
        StatementKind::Variables(_)
        | StatementKind::Expression(_)
        | StatementKind::Return(_)
        | StatementKind::Break => None,
    }
}

fn expression_construct(expression: &Expression) -> SourceConstruct {
    match &expression.kind {
        ExpressionKind::Assign { .. } => SourceConstruct::Assignment,
        ExpressionKind::Call { callee, .. } => match &callee.kind {
            ExpressionKind::Variable(name) if name.eq_ignore_ascii_case("leia") => {
                SourceConstruct::Input
            }
            ExpressionKind::Variable(name)
                if name.eq_ignore_ascii_case("escreva")
                    || name.eq_ignore_ascii_case("escreval") =>
            {
                SourceConstruct::Output
            }
            ExpressionKind::Member { .. } => SourceConstruct::MethodCall,
            _ => SourceConstruct::Call,
        },
        _ => SourceConstruct::Other,
    }
}

fn expression_command(expression: &Expression) -> Option<String> {
    let ExpressionKind::Call { callee, .. } = &expression.kind else {
        return None;
    };
    match &callee.kind {
        ExpressionKind::Variable(name) | ExpressionKind::Member { name, .. } => Some(name.clone()),
        _ => None,
    }
}

fn expression_name(expression: &Expression) -> Option<String> {
    match &expression.kind {
        ExpressionKind::Variable(name) => Some(name.clone()),
        ExpressionKind::Member { target, name } => {
            Some(format!("{}.{}", expression_name(target)?, name))
        }
        ExpressionKind::Index { target, .. } => expression_name(target),
        _ => None,
    }
}

fn source_variable(variable: &Variable) -> SourceSymbol {
    SourceSymbol {
        name: variable.name.clone(),
        type_name: type_name(variable.ty).to_owned(),
        is_constant: variable.is_constant,
        by_reference: false,
        dimensions: variable
            .dimensions
            .iter()
            .map(|dimension| match dimension {
                Some(expression) => SourceDimension {
                    lower_bound: Some(0),
                    upper_bound: match expression.kind {
                        ExpressionKind::Integer(size) => Some(size.saturating_sub(1)),
                        _ => None,
                    },
                },
                None => SourceDimension {
                    lower_bound: None,
                    upper_bound: None,
                },
            })
            .collect(),
        initializer: variable.initializer.as_ref().map(expression_text),
    }
}

fn expression_text(expression: &Expression) -> String {
    match &expression.kind {
        ExpressionKind::Integer(value) => value.to_string(),
        ExpressionKind::Real(value) => value.to_string(),
        ExpressionKind::Logical(value) => if *value { "verdadeiro" } else { "falso" }.to_owned(),
        ExpressionKind::Character(value) => format!("'{value}'"),
        ExpressionKind::String(value) => format!("\"{value}\""),
        ExpressionKind::ArrayLiteral(values) => format!(
            "{{{}}}",
            values
                .iter()
                .map(expression_text)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExpressionKind::Variable(name) => name.clone(),
        _ => "expressão".to_owned(),
    }
}

fn type_name(data_type: Type) -> &'static str {
    match data_type {
        Type::Integer => "inteiro",
        Type::Real => "real",
        Type::Logical => "logico",
        Type::Character => "caracter",
        Type::String => "cadeia",
        Type::Void => "vazio",
    }
}

#[cfg(test)]
mod selection_tests {
    use super::*;

    fn selected(source: &str, line: usize) -> Option<SourceLineAnalysis> {
        let SourceLineAnalysisOutcome::Complete {
            analysis,
            diagnostics,
        } = profile_adapter(source, line, &|| false)
        else {
            panic!("expected complete analysis");
        };
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        analysis
    }

    #[test]
    fn studio_nested_library_calls_keep_the_import_and_arguments() {
        let source = r#"programa {
  inclua biblioteca Matematica --> m
  funcao inteiro dobro(inteiro n) {
    se (n > 0) {
      m.potencia(2, n)
    }
    retorne n
  }
  funcao inicio() {}
}"#;
        let call = selected(source, 5).unwrap().call.expect("library call");
        assert_eq!(call.receiver.as_deref(), Some("m"));
        assert_eq!(call.member, "potencia");
        assert_eq!(call.library.as_deref(), Some("Matematica"));
        assert_eq!(call.arguments, ["2", "n"]);
        assert_eq!(
            selected(source, 7).unwrap().return_type.as_deref(),
            Some("inteiro")
        );
        assert!(selected(source, 6).is_none());
    }

    #[test]
    fn studio_braces_and_comments_do_not_hide_nested_statements() {
        let source = r#"programa {
  funcao inicio() {
    se (verdadeiro)
    {
      // ação { }
      escreva("ação, (x)")
    }
  }
}"#;
        assert!(selected(source, 4).is_none());
        assert!(selected(source, 5).is_none());
        assert_eq!(
            selected(source, 6).unwrap().construct,
            SourceConstruct::Output
        );
    }
}

#[cfg(test)]
#[path = "../../../../tests/learning/portugol_tests.rs"]
mod tests;

pub(crate) fn declared_array_bounds(
    source: &str,
    is_cancelled: &impl Fn() -> bool,
) -> Option<HashMap<String, Vec<SourceDimension>>> {
    let mut arrays = HashMap::new();
    let mut ambiguous = HashSet::new();
    for source_line in source.lines() {
        if is_cancelled() {
            return None;
        }
        let characters = source_line.trim().chars().collect::<Vec<_>>();
        let mut cursor = 0;
        let Some(type_name) = read_identifier(&characters, &mut cursor) else {
            continue;
        };
        if !matches!(
            type_name.to_lowercase().as_str(),
            "inteiro" | "real" | "logico" | "caracter" | "caractere" | "cadeia"
        ) {
            continue;
        }

        read_array_declarations(&characters, cursor, &mut arrays, &mut ambiguous);
    }
    Some(arrays)
}

fn read_array_declarations(
    characters: &[char],
    mut cursor: usize,
    arrays: &mut HashMap<String, Vec<SourceDimension>>,
    ambiguous: &mut HashSet<String>,
) {
    loop {
        skip_spaces(characters, &mut cursor);
        let Some(name) = read_identifier(characters, &mut cursor) else {
            break;
        };
        skip_spaces(characters, &mut cursor);
        let mut dimensions = Vec::new();
        while characters.get(cursor) == Some(&'[') {
            cursor += 1;
            skip_spaces(characters, &mut cursor);
            let Some(size) = read_integer(characters, &mut cursor) else {
                break;
            };
            skip_spaces(characters, &mut cursor);
            if characters.get(cursor) != Some(&']') {
                break;
            }
            cursor += 1;
            dimensions.push(SourceDimension {
                lower_bound: (size > 0).then_some(0),
                upper_bound: (size > 0).then_some(size - 1),
            });
            skip_spaces(characters, &mut cursor);
        }
        if !dimensions.is_empty()
            && dimensions
                .iter()
                .all(|dimension| dimension.upper_bound.is_some())
        {
            insert_unique_bounds(
                arrays,
                ambiguous,
                &name,
                dimensions,
                crate::languages::model::Language::Portugol
                    .profile()
                    .case_sensitive_identifiers,
            );
        }
        cursor = skip_to_top_level_comma(characters, cursor);
        if characters.get(cursor) != Some(&',') {
            break;
        }
        cursor += 1;
    }
}

pub(crate) fn profile_declared_array_bounds(
    _source: &str,
    masked_source: &str,
    is_cancelled: &dyn Fn() -> bool,
) -> Option<HashMap<String, Vec<SourceDimension>>> {
    declared_array_bounds(masked_source, &|| is_cancelled())
}

#[cfg(test)]
mod prepared_tests {
    use super::*;

    #[test]
    fn prepared_program_matches_fresh_analysis_for_each_line() {
        for source in [
            "programa {\n funcao inicio() {\n inteiro x = 1\n escreva(x)\n }\n}",
            "programa {\n funcao inicio() {\n inteiro x =\n escreva(2)\n }\n}",
        ] {
            let prepared = PreparedProgram::new(source, &|| false);
            for line in 1..=source.lines().count() + 1 {
                assert_eq!(
                    prepared.analyze(source, line),
                    profile_adapter(source, line, &|| false)
                );
            }
        }
    }
}
