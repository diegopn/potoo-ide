use crate::languages::model::{SourceConstruct, SourceLineAnalysisOutcome, SourceSymbol};

pub(crate) fn profile_adapter(
    source: &str,
    one_based_line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    let mut outcome = crate::languages::support::basic_learning_adapter(
        source,
        one_based_line,
        is_cancelled,
        super::diagnostics::analyze,
        classify_line,
    );
    if let SourceLineAnalysisOutcome::Complete {
        analysis: Some(analysis),
        ..
    } = &mut outcome
    {
        let raw = source
            .lines()
            .nth(one_based_line.saturating_sub(1))
            .unwrap_or_default()
            .trim();
        let body = member(super::debug_trace::code(raw).trim());
        match analysis.construct {
            SourceConstruct::VariableDeclaration => {
                analysis.variables.clear();
                if let Some(rest) = strip_word(body, "CONSTANT ") {
                    if let Some((name, value)) = rest.split_once('=') {
                        if let Some(mut symbol) = symbol(name, "?") {
                            symbol.is_constant = true;
                            symbol.initializer = Some(value.trim().to_owned());
                            analysis.variables.push(symbol);
                        }
                    }
                } else {
                    let rest = strip_word(body, "DECLARE ").unwrap_or(body);
                    if let Some((name, kind)) = rest.split_once(':')
                        && let Some(value) = symbol(name, kind)
                    {
                        analysis.variables.push(value);
                    }
                }
            }
            SourceConstruct::Function | SourceConstruct::Procedure => {
                if let Some((head, tail)) = body.split_once('(') {
                    analysis.name = head.split_whitespace().last().map(str::to_owned);
                    if let Some((parameters, suffix)) = tail.split_once(')') {
                        analysis.parameters = super::debug_trace::split_parameters(parameters)
                            .into_iter()
                            .filter_map(|parameter| {
                                let (name, kind) = parameter.trim().split_once(':')?;
                                let by_reference = strip_word(name.trim(), "BYREF ").is_some();
                                let name = strip_word(name.trim(), "BYREF ")
                                    .or_else(|| strip_word(name.trim(), "BYVAL "))
                                    .unwrap_or(name.trim());
                                let mut value = symbol(name, kind)?;
                                value.by_reference = by_reference;
                                Some(value)
                            })
                            .collect();
                        analysis.return_type =
                            strip_word(suffix.trim(), "RETURNS ").map(str::to_owned);
                    }
                }
            }
            _ => (),
        }
    }
    outcome
}

fn strip_word<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.get(..prefix.len())
        .filter(|word| word.eq_ignore_ascii_case(prefix))
        .map(|_| text[prefix.len()..].trim_start())
}

fn member(text: &str) -> &str {
    strip_word(text, "PRIVATE ")
        .or_else(|| strip_word(text, "PUBLIC "))
        .unwrap_or(text)
}

fn symbol(name: &str, kind: &str) -> Option<SourceSymbol> {
    let name = name.trim();
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    Some(SourceSymbol {
        name: name.to_owned(),
        type_name: kind.trim().to_owned(),
        is_constant: false,
        by_reference: false,
        dimensions: Vec::new(),
        initializer: None,
    })
}

fn classify_line(code: &str) -> (SourceConstruct, Option<String>) {
    let masked = crate::languages::support::without_literals_and_comments(code);
    let original = masked.trim();
    let line = member(original);
    let keyword = line.split_whitespace().next().unwrap_or_default();
    if original != line
        && !line.contains("<-")
        && !line.contains('←')
        && line.contains(':')
        && !keyword.eq_ignore_ascii_case("FUNCTION")
        && !keyword.eq_ignore_ascii_case("PROCEDURE")
        && !keyword.eq_ignore_ascii_case("DECLARE")
    {
        return (
            SourceConstruct::VariableDeclaration,
            line.split(':').next().map(|s| s.trim().to_owned()),
        );
    }
    let construct = match keyword.to_ascii_uppercase().as_str() {
        "DECLARE" | "CONSTANT" => SourceConstruct::VariableDeclaration,
        "PROCEDURE" => SourceConstruct::Procedure,
        "FUNCTION" => SourceConstruct::Function,
        "OUTPUT" => SourceConstruct::Output,
        "INPUT" => SourceConstruct::Input,
        "IF" | "CASE" => SourceConstruct::Decision,
        "FOR" | "WHILE" | "REPEAT" => SourceConstruct::Loop,
        "RETURN" => SourceConstruct::Return,
        "CALL" => SourceConstruct::Call,
        "CLASS" | "TYPE" | "OPENFILE" | "READFILE" | "WRITEFILE" | "CLOSEFILE" | "SEEK"
        | "GETRECORD" | "PUTRECORD" => SourceConstruct::Other,
        _ if line.contains("<-") || line.contains('←') => {
            let target = line
                .split_once("<-")
                .or_else(|| line.split_once('←'))
                .map(|(target, _)| target.trim().to_owned());
            return (SourceConstruct::Assignment, target);
        }
        _ => return (SourceConstruct::Unrecognized, None),
    };
    (construct, Some(keyword.to_ascii_lowercase()))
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
        assert_ne!(classify_line("\"a <- b\"").0, SourceConstruct::Assignment);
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
