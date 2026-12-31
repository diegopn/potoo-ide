use crate::languages::model::{
    SourceCall, SourceConstruct, SourceDimension, SourceLineAnalysis, SourceLineAnalysisOutcome,
    SourceSymbol,
};
use potoo_glossa_interpreter as glossa;

#[cfg(test)]
pub(crate) fn logical_statement(source: &str, line: usize) -> Option<String> {
    glossa::editor_statement(source, line)
}

fn type_name(ty: glossa::Type) -> String {
    match ty {
        glossa::Type::Integer => "ΑΚΕΡΑΙΕΣ",
        glossa::Type::Real => "ΠΡΑΓΜΑΤΙΚΕΣ",
        glossa::Type::Character => "ΧΑΡΑΚΤΗΡΕΣ",
        glossa::Type::Logical => "ΛΟΓΙΚΕΣ",
    }
    .to_owned()
}

fn symbol(symbol: glossa::EditorSymbol) -> SourceSymbol {
    SourceSymbol {
        name: symbol.name,
        type_name: type_name(symbol.ty),
        is_constant: symbol.constant.is_some(),
        by_reference: false,
        dimensions: symbol
            .dimensions
            .into_iter()
            .map(|upper| SourceDimension {
                lower_bound: Some(1),
                upper_bound: upper.and_then(|value| i64::try_from(value).ok()),
            })
            .collect(),
        initializer: symbol.constant.map(|value| value.to_string()),
    }
}

pub(crate) fn profile_adapter(
    source: &str,
    line: usize,
    cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let diagnostics = super::diagnostics::analyze(source);
    let analysis = (|| {
        let program = super::analysis_cache::parse(source, cancelled)?;
        let native = program.editor_analysis(source, line).or_else(|| {
            let scope = program.editor_scope(line);
            let variables = scope
                .symbols
                .into_iter()
                .filter(|symbol| symbol.span.line == line)
                .collect::<Vec<_>>();
            if variables.is_empty() {
                return None;
            }
            Some(glossa::EditorAnalysis {
                line,
                column: 1,
                kind: if variables.iter().all(|symbol| symbol.constant.is_some()) {
                    glossa::EditorLineKind::ConstantDeclaration
                } else {
                    glossa::EditorLineKind::VariableDeclaration
                },
                name: None,
                return_type: None,
                parameters: Vec::new(),
                variables,
                call: None,
            })
        })?;
        use glossa::EditorLineKind::*;
        let construct = match native.kind {
            Program => SourceConstruct::Program,
            Function => SourceConstruct::Function,
            Procedure => SourceConstruct::Procedure,
            VariableDeclaration | ConstantDeclaration => SourceConstruct::VariableDeclaration,
            Output => SourceConstruct::Output,
            Input => SourceConstruct::Input,
            Decision => SourceConstruct::Decision,
            Loop => SourceConstruct::Loop,
            Call => SourceConstruct::Call,
            Assignment => SourceConstruct::Assignment,
            Return => SourceConstruct::Return,
        };
        Some(SourceLineAnalysis {
            line: native.line,
            column: native.column,
            construct,
            name: native.name,
            return_type: native.return_type.map(|ty| {
                match ty {
                    glossa::Type::Integer => "ΑΚΕΡΑΙΑ",
                    glossa::Type::Real => "ΠΡΑΓΜΑΤΙΚΗ",
                    glossa::Type::Character => "ΧΑΡΑΚΤΗΡΑΣ",
                    glossa::Type::Logical => "ΛΟΓΙΚΗ",
                }
                .to_owned()
            }),
            parameters: native.parameters.into_iter().map(symbol).collect(),
            variables: native.variables.into_iter().map(symbol).collect(),
            call: native.call.map(|call| SourceCall {
                receiver: None,
                member: call.member,
                arguments: call.arguments,
                library: None,
            }),
        })
    })();
    if cancelled() {
        SourceLineAnalysisOutcome::Cancelled
    } else {
        SourceLineAnalysisOutcome::Complete {
            analysis,
            diagnostics,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn analyze(source: &str, line: usize) -> SourceLineAnalysis {
        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(a), ..
        } = profile_adapter(source, line, &|| false)
        else {
            panic!("missing analysis at line {line}")
        };
        a
    }
    #[test]
    fn recognizes_punctuation_and_continuations_on_each_physical_line() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ:α,\n& β[2]\nΑΡΧΗ\nΑΝ(ΑΛΗΘΗΣ) ΤΟΤΕ\nΓΡΑΨΕ α,\n& β[1]\nΤΕΛΟΣ_ΑΝ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        assert!(super::super::diagnostics::analyze(source).is_empty());
        for line in [3, 4] {
            let analysis = analyze(source, line);
            assert_eq!(analysis.construct, SourceConstruct::VariableDeclaration);
            assert_eq!(analysis.variables.len(), 2);
            assert_eq!(analysis.variables[1].dimensions[0].upper_bound, Some(2));
        }
        assert_eq!(analyze(source, 6).construct, SourceConstruct::Decision);
        for line in [7, 8] {
            assert_eq!(analyze(source, line).construct, SourceConstruct::Output);
            assert!(logical_statement(source, line).unwrap().contains("β[1]"));
        }
    }

    #[test]
    fn routine_dimensions_only_resolve_constants_declared_in_that_routine() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ G(a)\nΣΤΑΘΕΡΕΣ\nM = 2\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[M], b[N]\nΑΡΧΗ\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
        let analysis = analyze(source, 10);
        assert_eq!(analysis.variables[0].dimensions[0].upper_bound, Some(2));
        assert_eq!(analysis.variables[1].dimensions[0].upper_bound, None);
        let header = analyze(source, 6);
        assert_eq!(header.parameters[0].dimensions[0].upper_bound, Some(2));
        assert_eq!(header.parameters[0].type_name, "ΑΚΕΡΑΙΕΣ");
    }

    #[test]
    fn continued_parameter_declarations_preserve_types_and_bounds() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ G(a, b)\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a,\n& b[N, 2]\nΑΡΧΗ\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
        assert!(potoo_glossa_interpreter::parse(source).is_ok());
        let header = analyze(source, 4);
        assert_eq!(header.parameters[1].type_name, "ΑΚΕΡΑΙΕΣ");
        assert_eq!(header.parameters[1].dimensions[0].upper_bound, Some(3));
        assert_eq!(header.parameters[1].dimensions[1].upper_bound, Some(2));
    }

    #[test]
    fn recognizes_constants_arrays_and_function_result() {
        let s = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[3, 2], b\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(x): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nf <- x\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
        assert!(analyze(s, 3).variables[0].is_constant);
        assert_eq!(analyze(s, 5).variables[0].dimensions.len(), 2);
        assert_eq!(analyze(s, 12).construct, SourceConstruct::Return);
    }
}
