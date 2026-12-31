use crate::languages::model::{
    SourceCall, SourceConstruct, SourceLineAnalysis, SourceLineAnalysisOutcome, SourceSymbol,
};
use potoo_cambridge_pseudocode_interpreter as cambridge;

pub(crate) fn profile_adapter(
    source: &str,
    line: usize,
    cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    crate::languages::editor::learning_from_editor(
        source,
        line,
        cancelled,
        super::diagnostics::analyze,
        || {
            let raw = source.lines().nth(line.checked_sub(1)?)?;
            let native = cambridge::inspect_line(raw)?;
            use cambridge::EditorConstruct::*;
            let construct = match native.construct {
                Function => SourceConstruct::Function,
                Procedure => SourceConstruct::Procedure,
                Declaration => SourceConstruct::VariableDeclaration,
                Assignment => SourceConstruct::Assignment,
                Call => SourceConstruct::Call,
                MethodCall => SourceConstruct::MethodCall,
                Input => SourceConstruct::Input,
                Output => SourceConstruct::Output,
                Decision => SourceConstruct::Decision,
                Loop => SourceConstruct::Loop,
                Return => SourceConstruct::Return,
                Other => SourceConstruct::Other,
            };
            let symbol = |symbol: cambridge::EditorSymbol| SourceSymbol {
                name: symbol.name,
                type_name: symbol.type_name,
                is_constant: symbol.is_constant,
                by_reference: symbol.by_reference,
                dimensions: Vec::new(),
                initializer: symbol.initializer,
            };
            Some(SourceLineAnalysis {
                line,
                column: raw.chars().take_while(|c| c.is_whitespace()).count() + 1,
                construct,
                name: native.name.or(native.identifier),
                return_type: native.return_type,
                parameters: native.parameters.into_iter().map(symbol).collect(),
                variables: native.variables.into_iter().map(symbol).collect(),
                call: native.call.map(|call| SourceCall {
                    receiver: call.receiver,
                    member: call.member,
                    arguments: call.arguments,
                    library: None,
                }),
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analysis(source: &str, line: usize) -> crate::languages::model::SourceLineAnalysis {
        let SourceLineAnalysisOutcome::Complete {
            analysis: Some(analysis),
            diagnostics,
        } = profile_adapter(source, line, &|| false)
        else {
            panic!("missing analysis at line {line}")
        };
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        analysis
    }

    #[test]
    fn profile_recognizes_structures_and_file_commands() {
        let source = "TYPE Student\nDECLARE score : INTEGER\nENDTYPE\nDECLARE student1 : Student\nCLASS Counter\nPRIVATE DECLARE value : INTEGER\nENDCLASS\nOPENFILE \"students.dat\" FOR RANDOM\nSEEK \"students.dat\", 1\nPUTRECORD \"students.dat\", student1\nGETRECORD \"students.dat\", student1\nCLOSEFILE \"students.dat\"\nOPENFILE \"notes.txt\" FOR WRITE\nWRITEFILE \"notes.txt\", \"value\"\nCLOSEFILE \"notes.txt\"\nOPENFILE \"notes.txt\" FOR READ\nREADFILE \"notes.txt\", text\nCLOSEFILE \"notes.txt\"\nDECLARE text : STRING";
        for (line, keyword) in [
            (1, "type"),
            (5, "class"),
            (8, "openfile"),
            (9, "seek"),
            (10, "putrecord"),
            (11, "getrecord"),
            (12, "closefile"),
            (14, "writefile"),
            (17, "readfile"),
        ] {
            let result = analysis(source, line);
            assert_eq!(result.construct, SourceConstruct::Other);
            assert_eq!(result.name.as_deref(), Some(keyword));
        }
        let field = analysis(source, 6);
        assert_eq!(field.variables[0].name, "value");
        assert_eq!(field.variables[0].type_name, "INTEGER");
        assert!(cambridge::inspect_line("\"a <- b\"").is_none());
    }

    #[test]
    fn profile_preserves_parameter_names_types_and_passing_modes() {
        let source = "PROCEDURE Change(BYREF Amount : INTEGER, BYVAL Label : STRING)\nOUTPUT Label\nENDPROCEDURE";
        let result = analysis(source, 1);
        assert_eq!(result.name.as_deref(), Some("Change"));
        assert_eq!(result.parameters.len(), 2);
        assert_eq!(
            (
                &*result.parameters[0].name,
                &*result.parameters[0].type_name,
                result.parameters[0].by_reference
            ),
            ("Amount", "INTEGER", true)
        );
        assert_eq!(
            (
                &*result.parameters[1].name,
                &*result.parameters[1].type_name,
                result.parameters[1].by_reference
            ),
            ("Label", "STRING", false)
        );
    }
}
