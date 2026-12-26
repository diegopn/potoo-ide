use crate::features::learning::source_call;
use crate::features::source::{RecoveryStatus, SourceIndex, recover_parse};
use crate::languages::model::{
    SourceCall, SourceConstruct, SourceDiagnostic, SourceDiagnosticKind, SourceDimension,
    SourceLineAnalysis, SourceLineAnalysisOutcome, SourceSymbol,
};
use potoo_potigol_interpreter::{Diagnostic, DiagnosticKind, TypeInfo, ValueType, ast::*, parse};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    if one_based_line == 0 || one_based_line > SourceIndex::new(source).line_count() {
        return SourceLineAnalysisOutcome::Complete {
            analysis: None,
            diagnostics: Vec::new(),
        };
    }

    let recovered = recover_parse(
        source,
        parse,
        |diagnostic: &Diagnostic| (diagnostic.span.start.line, diagnostic.span.start.column),
        crate::languages::potigol::syntax_analysis::views::mask_diagnostic_statement,
        is_cancelled,
    );
    let mut diagnostics = recovered
        .diagnostics
        .into_iter()
        .map(|diagnostic| to_source_diagnostic(source, diagnostic))
        .collect::<Vec<_>>();

    match recovered.status {
        RecoveryStatus::Cancelled => SourceLineAnalysisOutcome::Cancelled,
        RecoveryStatus::Stalled | RecoveryStatus::LimitReached => {
            SourceLineAnalysisOutcome::Incomplete { diagnostics }
        }
        RecoveryStatus::Complete => {
            let Some(program) = recovered.program else {
                return SourceLineAnalysisOutcome::Incomplete { diagnostics };
            };
            let mut analysis = if diagnostics
                .iter()
                .any(|diagnostic| diagnostic.line == one_based_line)
            {
                None
            } else {
                analyze_program_line(source, &program, one_based_line, None)
            };
            if analysis.as_ref().is_some_and(|analysis| {
                analysis
                    .variables
                    .iter()
                    .any(|variable| variable.type_name == "?")
            }) && let Ok(type_info) = potoo_potigol_interpreter::check(&program)
            {
                analysis = analyze_program_line(source, &program, one_based_line, Some(&type_info));
            }
            if let Some(diagnostic) = analysis
                .as_ref()
                .and_then(|analysis| missing_jerimum_import_diagnostic(&program, analysis))
            {
                diagnostics.push(diagnostic);
            }
            SourceLineAnalysisOutcome::Complete {
                analysis,
                diagnostics,
            }
        }
    }
}

fn to_source_diagnostic(source: &str, diagnostic: Diagnostic) -> SourceDiagnostic {
    let kind = match diagnostic.kind {
        DiagnosticKind::Lexical => SourceDiagnosticKind::Lexical,
        DiagnosticKind::Syntax => SourceDiagnosticKind::Syntax,
        DiagnosticKind::Type => SourceDiagnosticKind::Type,
        DiagnosticKind::Runtime => SourceDiagnosticKind::Runtime,
    };
    let (line, column) = crate::languages::potigol::diagnostics::missing_output_argument_location(
        source,
        kind,
        &diagnostic.message,
        diagnostic.span.start.line,
    )
    .unwrap_or((diagnostic.span.start.line, diagnostic.span.start.column));
    SourceDiagnostic::at_line(kind, diagnostic.message, line, column)
}

fn analyze_program_line(
    source: &str,
    program: &Program,
    line: usize,
    type_info: Option<&TypeInfo>,
) -> Option<SourceLineAnalysis> {
    let jerimum_imported = jerimum_imported(program);
    let mut analysis = analyze_statements(
        source,
        &program.statements,
        line,
        jerimum_imported,
        type_info,
    );
    if jerimum_imported
        && let Some(call) = analysis
            .as_mut()
            .and_then(|analysis| analysis.call.as_mut())
        && super::jerimum::GRAPHICS_METHODS.contains(&call.member.as_str())
        && graphics_receiver_at_line(program, line, call.receiver.as_deref())
    {
        call.library = Some("jerimum".to_owned());
    }
    analysis
}

fn jerimum_imported(program: &Program) -> bool {
    program
        .statements
        .iter()
        .any(|statement| matches!(&statement.kind, StmtKind::Import(name) if name == "jerimum"))
}

fn missing_jerimum_import_diagnostic(
    program: &Program,
    analysis: &SourceLineAnalysis,
) -> Option<SourceDiagnostic> {
    if jerimum_imported(program) {
        return None;
    }
    let call = analysis.call.as_ref()?;
    let confirmed_jerimum_call = match (call.receiver.as_deref(), call.member.as_str()) {
        (Some("jogo" | "Jogo"), "iniciar") => call.arguments.len() <= 6,
        (Some("Desenho"), "incluir") => call.arguments.len() == 2,
        (Some(receiver), member) if super::jerimum::GRAPHICS_METHODS.contains(&member) => {
            graphics_receiver_at_line(program, analysis.line, Some(receiver))
        }
        _ => false,
    };
    confirmed_jerimum_call.then(|| {
        SourceDiagnostic::at_line(
            SourceDiagnosticKind::StaticAnalysis,
            "A chamada pertence à biblioteca Jerimum, mas ela não foi importada. Adicione `use \"jerimum\"` no início do arquivo.".to_owned(),
            analysis.line,
            analysis.column,
        )
    })
}

pub(super) fn graphics_receiver_at_line(
    program: &Program,
    line: usize,
    receiver: Option<&str>,
) -> bool {
    let Some(receiver) = receiver else {
        return false;
    };
    program.statements.iter().any(|statement| {
        let StmtKind::Function(function) = &statement.kind else {
            return false;
        };
        function.span.start.line <= line
            && function.span.end.line >= line
            && function.parameters.iter().any(|parameter| {
                parameter.name == receiver
                    && parameter.annotation.as_ref().is_some_and(|annotation| {
                        matches!(
                            &annotation.kind,
                            TypeExprKind::Named(name, arguments)
                                if name == "Graphics2D" && arguments.is_empty()
                        )
                    })
            })
    })
}

fn analyze_statements(
    source: &str,
    statements: &[Stmt],
    line: usize,
    jerimum_imported: bool,
    type_info: Option<&TypeInfo>,
) -> Option<SourceLineAnalysis> {
    for statement in statements {
        if statement.span.start.line == line {
            let analysis = analyze_statement(source, statement, jerimum_imported, type_info);
            if analysis.construct != SourceConstruct::Unrecognized {
                return Some(analysis);
            }
        }
        if let Some(analysis) =
            analyze_nested_statement(source, statement, line, jerimum_imported, type_info)
        {
            return Some(analysis);
        }
    }
    None
}

fn analyze_nested_statement(
    source: &str,
    statement: &Stmt,
    line: usize,
    jerimum_imported: bool,
    type_info: Option<&TypeInfo>,
) -> Option<SourceLineAnalysis> {
    match &statement.kind {
        StmtKind::Function(function) => {
            analyze_function_body(source, &function.body, line, jerimum_imported, type_info)
        }
        StmtKind::Type(declaration) => declaration.methods.iter().find_map(|method| {
            if method.span.start.line == line {
                let mut analysis =
                    empty_analysis(line, method.span.start.column, SourceConstruct::Function);
                analysis.name = Some(method.name.clone());
                analysis.return_type = method.return_type.as_ref().map(type_name);
                return Some(analysis);
            }
            analyze_function_body(source, &method.body, line, jerimum_imported, type_info)
        }),
        StmtKind::Block(block) => {
            analyze_statements(source, &block.statements, line, jerimum_imported, type_info)
        }
        StmtKind::While { condition, body } => {
            analyze_nested_expression(source, condition, line, jerimum_imported, type_info).or_else(
                || analyze_statements(source, &body.statements, line, jerimum_imported, type_info),
            )
        }
        StmtKind::For { generators, body } => {
            analyze_generators(source, generators, line, jerimum_imported, type_info).or_else(
                || analyze_statements(source, &body.statements, line, jerimum_imported, type_info),
            )
        }
        StmtKind::Expression(expression)
        | StmtKind::Binding {
            value: expression, ..
        }
        | StmtKind::Assignment {
            value: expression, ..
        }
        | StmtKind::Output {
            value: expression, ..
        }
        | StmtKind::Return(Some(expression)) => {
            analyze_nested_expression(source, expression, line, jerimum_imported, type_info)
        }
        _ => None,
    }
}

fn analyze_function_body(
    source: &str,
    body: &FunctionBody,
    line: usize,
    jerimum_imported: bool,
    type_info: Option<&TypeInfo>,
) -> Option<SourceLineAnalysis> {
    match body {
        FunctionBody::Block(block) => {
            analyze_statements(source, &block.statements, line, jerimum_imported, type_info)
        }
        FunctionBody::Expression(expression) => {
            if expression.span.start.line == line {
                let analysis = analyze_expression(source, expression, jerimum_imported);
                if analysis.construct != SourceConstruct::Unrecognized {
                    return Some(analysis);
                }
            }
            analyze_nested_expression(source, expression, line, jerimum_imported, type_info)
        }
        FunctionBody::Abstract => None,
    }
}

fn analyze_generators(
    source: &str,
    generators: &[ForGenerator],
    line: usize,
    jerimum_imported: bool,
    type_info: Option<&TypeInfo>,
) -> Option<SourceLineAnalysis> {
    generators.iter().find_map(|generator| {
        let expressions: Vec<&Expr> = match &generator.source {
            ForSource::Range { start, end, step } => {
                let mut expressions = vec![start, end];
                expressions.extend(step.iter());
                expressions
            }
            ForSource::Iterable(expression) => vec![expression],
        };
        if let Some(condition) = &generator.condition
            && condition.span.start.line == line
        {
            let mut analysis =
                empty_analysis(line, condition.span.start.column, SourceConstruct::Decision);
            analysis.name = Some("se".to_owned());
            return Some(analysis);
        }
        expressions.into_iter().find_map(|expression| {
            analyze_nested_expression(source, expression, line, jerimum_imported, type_info)
        })
    })
}

fn analyze_nested_expression(
    source: &str,
    expression: &Expr,
    line: usize,
    jerimum_imported: bool,
    type_info: Option<&TypeInfo>,
) -> Option<SourceLineAnalysis> {
    if line < expression.span.start.line || line > expression.span.end.line {
        return None;
    }
    match &expression.kind {
        ExprKind::Match { value, cases } => {
            if expression.span.start.line == line {
                let mut analysis = empty_analysis(
                    line,
                    expression.span.start.column,
                    SourceConstruct::Decision,
                );
                analysis.name = Some("escolha".to_owned());
                return Some(analysis);
            }
            analyze_nested_expression(source, value, line, jerimum_imported, type_info).or_else(
                || {
                    cases.iter().find_map(|case| {
                        if case.span.start.line == line {
                            let mut analysis = empty_analysis(
                                line,
                                case.span.start.column,
                                SourceConstruct::Decision,
                            );
                            analysis.name = Some("caso".to_owned());
                            return Some(analysis);
                        }
                        analyze_statements(
                            source,
                            &case.value.statements,
                            line,
                            jerimum_imported,
                            type_info,
                        )
                    })
                },
            )
        }
        ExprKind::Comprehension { generators, body } | ExprKind::For { generators, body } => {
            if expression.span.start.line == line {
                let mut analysis =
                    empty_analysis(line, expression.span.start.column, SourceConstruct::Loop);
                analysis.name = Some("gere".to_owned());
                return Some(analysis);
            }
            analyze_generators(source, generators, line, jerimum_imported, type_info).or_else(
                || analyze_statements(source, &body.statements, line, jerimum_imported, type_info),
            )
        }
        ExprKind::Lambda { body, .. } => {
            analyze_function_body(source, body, line, jerimum_imported, type_info)
        }
        ExprKind::Conditional {
            condition,
            then_branch,
            else_branch,
        } => analyze_nested_expression(source, condition, line, jerimum_imported, type_info)
            .or_else(|| {
                analyze_statements(
                    source,
                    &then_branch.statements,
                    line,
                    jerimum_imported,
                    type_info,
                )
            })
            .or_else(|| {
                else_branch.as_ref().and_then(|block| {
                    analyze_statements(source, &block.statements, line, jerimum_imported, type_info)
                })
            }),
        ExprKind::While { condition, body } => {
            analyze_nested_expression(source, condition, line, jerimum_imported, type_info).or_else(
                || analyze_statements(source, &body.statements, line, jerimum_imported, type_info),
            )
        }
        ExprKind::Block(block) => {
            analyze_statements(source, &block.statements, line, jerimum_imported, type_info)
        }
        ExprKind::Binary { left, right, .. } => {
            analyze_nested_expression(source, left, line, jerimum_imported, type_info).or_else(
                || analyze_nested_expression(source, right, line, jerimum_imported, type_info),
            )
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Member {
            receiver: operand, ..
        } => analyze_nested_expression(source, operand, line, jerimum_imported, type_info),
        ExprKind::Call { callee, arguments } => analyze_nested_expression(
            source,
            callee,
            line,
            jerimum_imported,
            type_info,
        )
        .or_else(|| {
            arguments.iter().find_map(|argument| {
                analyze_nested_expression(source, argument, line, jerimum_imported, type_info)
            })
        }),
        ExprKind::Index { receiver, indices } => {
            analyze_nested_expression(source, receiver, line, jerimum_imported, type_info).or_else(
                || {
                    indices.iter().find_map(|index| {
                        analyze_nested_expression(source, index, line, jerimum_imported, type_info)
                    })
                },
            )
        }
        ExprKind::Tuple(items) | ExprKind::List(items) => items.iter().find_map(|item| {
            analyze_nested_expression(source, item, line, jerimum_imported, type_info)
        }),
        _ => None,
    }
}

fn analyze_statement(
    source: &str,
    statement: &Stmt,
    jerimum_imported: bool,
    type_info: Option<&TypeInfo>,
) -> SourceLineAnalysis {
    let line = statement.span.start.line;
    let column = statement.span.start.column;
    let mut analysis = empty_analysis(line, column, SourceConstruct::Unrecognized);
    match &statement.kind {
        StmtKind::Binding {
            pattern,
            annotation,
            mutable,
            value,
        } => {
            let input_call = call_in_expression(source, value, jerimum_imported);
            analysis.construct = if input_call.as_ref().is_some_and(is_potigol_input) {
                SourceConstruct::Input
            } else {
                match &value.kind {
                    ExprKind::Match { .. } => {
                        analysis.name = Some("escolha".to_owned());
                        SourceConstruct::Decision
                    }
                    ExprKind::Comprehension { .. } => {
                        analysis.name = Some("gere".to_owned());
                        SourceConstruct::Loop
                    }
                    _ => SourceConstruct::VariableDeclaration,
                }
            };
            analysis.variables = pattern_symbols(pattern, annotation.as_ref(), *mutable, type_info);
            analysis.call = input_call;
        }
        StmtKind::Assignment { target, value } => {
            analysis.call = call_in_expression(source, value, jerimum_imported);
            if let Some(call) = &analysis.call
                && is_potigol_input(call)
            {
                analysis.construct = SourceConstruct::Input;
                analysis.name = Some(call.member.clone());
            } else {
                analysis.construct = SourceConstruct::Assignment;
                analysis.name = expression_path(target);
            }
        }
        StmtKind::Function(function) => {
            analysis.construct = SourceConstruct::Function;
            analysis.name = Some(function.name.clone());
            analysis.return_type = function.return_type.as_ref().map(type_name);
            analysis.parameters = function
                .parameters
                .iter()
                .map(|parameter| SourceSymbol {
                    name: parameter.name.clone(),
                    type_name: parameter
                        .annotation
                        .as_ref()
                        .map(type_name)
                        .unwrap_or_else(|| "?".to_owned()),
                    is_constant: !parameter.mutable,
                    by_reference: false,
                    dimensions: Vec::new(),
                    initializer: None,
                })
                .collect();
        }
        StmtKind::Type(_) | StmtKind::TypeAlias { .. } => {}
        StmtKind::Import(library) => {
            analysis.construct = SourceConstruct::Import;
            analysis.name = Some(library.clone());
        }
        StmtKind::Block(block) => {
            analysis.construct = SourceConstruct::Unrecognized;
            if let Some(nested) =
                analyze_statements(source, &block.statements, line, jerimum_imported, type_info)
            {
                return nested;
            }
        }
        StmtKind::Output { newline, .. } => {
            analysis.construct = SourceConstruct::Output;
            analysis.name = Some(if *newline { "escreva" } else { "imprima" }.to_owned());
        }
        StmtKind::Return(_) => analysis.construct = SourceConstruct::Return,
        StmtKind::While { .. } => {
            analysis.construct = SourceConstruct::Loop;
            analysis.name = Some("enquanto".to_owned());
        }
        StmtKind::For { .. } => {
            analysis.construct = SourceConstruct::Loop;
            analysis.name = Some("para".to_owned());
        }
        StmtKind::Expression(expression) => {
            analysis = analyze_expression(source, expression, jerimum_imported);
        }
    }
    analysis
}

fn analyze_expression(
    source: &str,
    expression: &Expr,
    jerimum_imported: bool,
) -> SourceLineAnalysis {
    let mut analysis = empty_analysis(
        expression.span.start.line,
        expression.span.start.column,
        SourceConstruct::Unrecognized,
    );
    match &expression.kind {
        ExprKind::Call { callee, .. } => {
            let call = make_call(source, expression, callee, jerimum_imported);
            let is_input = is_potigol_input(&call);
            analysis.construct = if is_input {
                SourceConstruct::Input
            } else if call.receiver.is_some() {
                SourceConstruct::MethodCall
            } else {
                SourceConstruct::Call
            };
            if is_input {
                analysis.name = Some(call.member.clone());
            }
            analysis.call = Some(call);
        }
        ExprKind::Match { .. } => {
            analysis.construct = SourceConstruct::Decision;
            analysis.name = Some("escolha".to_owned());
        }
        ExprKind::Comprehension { .. } => {
            analysis.construct = SourceConstruct::Loop;
            analysis.name = Some("gere".to_owned());
        }
        ExprKind::Conditional { .. } => {
            analysis.construct = SourceConstruct::Decision;
            analysis.name = Some("se".to_owned());
        }
        ExprKind::While { .. } => {
            analysis.construct = SourceConstruct::Loop;
            analysis.name = Some("enquanto".to_owned());
        }
        ExprKind::For { .. } => {
            analysis.construct = SourceConstruct::Loop;
            analysis.name = Some("para".to_owned());
        }
        _ => {}
    }
    analysis
}

fn call_in_expression(
    source: &str,
    expression: &Expr,
    jerimum_imported: bool,
) -> Option<SourceCall> {
    match &expression.kind {
        ExprKind::Call { callee, .. } => {
            Some(make_call(source, expression, callee, jerimum_imported))
        }
        ExprKind::Binary { left, right, .. } => call_in_expression(source, left, jerimum_imported)
            .or_else(|| call_in_expression(source, right, jerimum_imported)),
        ExprKind::Unary { operand, .. } => call_in_expression(source, operand, jerimum_imported),
        ExprKind::Member { receiver, .. } | ExprKind::Index { receiver, .. } => {
            call_in_expression(source, receiver, jerimum_imported)
        }
        ExprKind::Conditional {
            condition,
            then_branch,
            else_branch,
        } => call_in_expression(source, condition, jerimum_imported)
            .or_else(|| {
                then_branch
                    .statements
                    .iter()
                    .find_map(|statement| call_in_statement(source, statement, jerimum_imported))
            })
            .or_else(|| {
                else_branch.as_ref().and_then(|block| {
                    block.statements.iter().find_map(|statement| {
                        call_in_statement(source, statement, jerimum_imported)
                    })
                })
            }),
        _ => None,
    }
}

fn call_in_statement(source: &str, statement: &Stmt, jerimum_imported: bool) -> Option<SourceCall> {
    match &statement.kind {
        StmtKind::Expression(expression)
        | StmtKind::Output {
            value: expression, ..
        }
        | StmtKind::Return(Some(expression)) => {
            call_in_expression(source, expression, jerimum_imported)
        }
        StmtKind::Binding { value, .. } | StmtKind::Assignment { value, .. } => {
            call_in_expression(source, value, jerimum_imported)
        }
        _ => None,
    }
}

fn make_call(source: &str, expression: &Expr, callee: &Expr, jerimum_imported: bool) -> SourceCall {
    let path = expression_path(callee).unwrap_or_else(|| "?".to_owned());
    let (receiver, member) = path
        .rsplit_once('.')
        .map_or((None, path.as_str()), |(receiver, member)| {
            (Some(receiver.to_owned()), member)
        });
    let library = (jerimum_imported
        && matches!(
            (receiver.as_deref(), member),
            (Some("jogo" | "Jogo"), "iniciar") | (Some("Desenho"), "incluir")
        ))
    .then(|| "jerimum".to_owned());
    source_call(
        source,
        expression.span.start.line,
        expression.span.start.column,
        receiver,
        member,
        library,
    )
}

fn expression_path(expression: &Expr) -> Option<String> {
    match &expression.kind {
        ExprKind::Identifier(name) => Some(name.clone()),
        ExprKind::Member { receiver, name } => {
            Some(format!("{}.{}", expression_path(receiver)?, name))
        }
        _ => None,
    }
}

fn is_potigol_input(call: &SourceCall) -> bool {
    matches!(
        call.member.as_str(),
        "leia_inteiro"
            | "leia_real"
            | "leia_numero"
            | "leia_número"
            | "leia_texto"
            | "leia_caractere"
            | "leia_logico"
            | "leia_inteiros"
            | "leia_reais"
            | "leia_numeros"
            | "leia_números"
            | "leia_textos"
    )
}

fn pattern_symbols(
    pattern: &Pattern,
    annotation: Option<&TypeExpr>,
    mutable: bool,
    type_info: Option<&TypeInfo>,
) -> Vec<SourceSymbol> {
    match &pattern.kind {
        PatternKind::Binding(name) => vec![SourceSymbol {
            name: name.clone(),
            type_name: annotation
                .map(type_name)
                .or_else(|| {
                    type_info
                        .and_then(|type_info| type_info.type_of(pattern.id))
                        .map(inferred_type_name)
                })
                .unwrap_or_else(|| "?".to_owned()),
            is_constant: !mutable,
            by_reference: false,
            dimensions: Vec::<SourceDimension>::new(),
            initializer: None,
        }],
        PatternKind::Tuple(patterns) | PatternKind::List(patterns) => patterns
            .iter()
            .flat_map(|pattern| pattern_symbols(pattern, annotation, mutable, type_info))
            .collect(),
        PatternKind::Constructor { fields, .. } => fields
            .iter()
            .flat_map(|pattern| pattern_symbols(pattern, annotation, mutable, type_info))
            .collect(),
        _ => Vec::new(),
    }
}

fn inferred_type_name(value_type: &ValueType) -> String {
    match value_type {
        ValueType::Variable(_) => "?".to_owned(),
        ValueType::Option(inner) => format!("Option[{}]", inferred_type_name(inner)),
        ValueType::List(inner) => format!("Lista[{}]", inferred_type_name(inner)),
        ValueType::MutableList(inner) => format!("Vetor[{}]", inferred_type_name(inner)),
        ValueType::Tuple(items) => format!(
            "({})",
            items
                .iter()
                .map(inferred_type_name)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ValueType::Function(arguments, result) => format!(
            "({}) -> {}",
            arguments
                .iter()
                .map(inferred_type_name)
                .collect::<Vec<_>>()
                .join(", "),
            inferred_type_name(result)
        ),
        value_type => value_type.to_string(),
    }
}

fn type_name(type_expr: &TypeExpr) -> String {
    match &type_expr.kind {
        TypeExprKind::Named(name, arguments) if arguments.is_empty() => name.clone(),
        TypeExprKind::Named(name, arguments) => format!(
            "{}[{}]",
            name,
            arguments
                .iter()
                .map(type_name)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        TypeExprKind::Tuple(items) => format!(
            "({})",
            items.iter().map(type_name).collect::<Vec<_>>().join(", ")
        ),
        TypeExprKind::Function(arguments, result) => format!(
            "({}) -> {}",
            arguments
                .iter()
                .map(type_name)
                .collect::<Vec<_>>()
                .join(", "),
            type_name(result)
        ),
    }
}

fn empty_analysis(line: usize, column: usize, construct: SourceConstruct) -> SourceLineAnalysis {
    SourceLineAnalysis {
        line,
        column,
        construct,
        name: None,
        return_type: None,
        parameters: Vec::new(),
        variables: Vec::new(),
        call: None,
    }
}

#[cfg(test)]
#[path = "../../../tests/learning/potigol_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "learning_tests.rs"]
mod structure_tests;
