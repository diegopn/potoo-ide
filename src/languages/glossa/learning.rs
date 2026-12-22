use crate::languages::model::{
    SourceConstruct, SourceDimension, SourceLineAnalysis, SourceLineAnalysisOutcome, SourceSymbol,
};

// A leading ampersand continues the preceding physical line.
pub(crate) fn logical_statement(source: &str, line: usize) -> Option<String> {
    let physical: Vec<_> = source
        .lines()
        .map(|line| super::views::source_line_code(line, 1))
        .collect();
    if line == 0 || line > physical.len() {
        return None;
    }
    let mut start = line - 1;
    while start > 0 && physical[start].trim_start().starts_with('&') {
        start -= 1;
    }
    let mut statement = physical[start].trim().to_owned();
    for line in physical.iter().skip(start + 1) {
        let Some(continuation) = line.trim_start().strip_prefix('&') else {
            break;
        };
        statement.push(' ');
        statement.push_str(continuation.trim());
    }
    // The parser accepts punctuation immediately after a keyword.
    let first = super::completion::identifier_at_start(&statement);
    let end = first.len();
    if end > 0
        && super::LANGUAGE_KEYWORDS
            .iter()
            .any(|keyword| keyword.to_uppercase() == first.to_uppercase())
        && statement[end..]
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace())
    {
        statement.insert(end, ' ');
    }
    Some(statement)
}

fn symbol(name: &str, kind: &str) -> Option<SourceSymbol> {
    let name = name.trim();
    let base = super::completion::identifier_at_start(name);
    if base.is_empty() {
        return None;
    }
    let dimensions = name[base.len()..]
        .trim()
        .strip_prefix('[')
        .and_then(|s| {
            s.split_once(']').map(|(dims, _)| {
                dims.split(',')
                    .map(|d| SourceDimension {
                        lower_bound: Some(1),
                        upper_bound: d.trim().parse().ok(),
                    })
                    .collect()
            })
        })
        .unwrap_or_default();
    Some(SourceSymbol {
        name: base.to_owned(),
        type_name: kind.trim().to_owned(),
        is_constant: false,
        by_reference: false,
        dimensions,
        initializer: None,
    })
}

fn constant_bounds(source: &str, line: usize) -> std::collections::HashMap<String, i64> {
    let mut global = std::collections::HashMap::new();
    let mut local = std::collections::HashMap::new();
    let mut section = String::new();
    let mut in_routine = false;
    for raw in super::views::without_literals_and_comments(source)
        .lines()
        .take(line)
    {
        let raw = raw.trim();
        let upper = raw.to_uppercase();
        match upper.split_whitespace().next().unwrap_or_default() {
            "ΣΥΝΑΡΤΗΣΗ" | "ΔΙΑΔΙΚΑΣΙΑ" => {
                in_routine = true;
                local.clear();
                section.clear();
            }
            "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ" | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => {
                in_routine = false;
                local.clear();
                section.clear();
            }
            "ΣΤΑΘΕΡΕΣ" | "ΜΕΤΑΒΛΗΤΕΣ" | "ΑΡΧΗ" => section = upper,
            _ if section == "ΣΤΑΘΕΡΕΣ" => {
                if let Some((name, value)) = raw.split_once('=')
                    && let Ok(value) = value.trim().parse::<i64>()
                {
                    if in_routine {
                        local.insert(name.trim().to_uppercase(), value);
                    } else {
                        global.insert(name.trim().to_uppercase(), value);
                    }
                }
            }
            _ => {}
        }
    }
    if in_routine { local } else { global }
}

fn resolve_bounds(
    symbol: &mut SourceSymbol,
    text: &str,
    bounds: &std::collections::HashMap<String, i64>,
) {
    if let Some((_, dimensions)) = text.split_once('[')
        && let Some((dimensions, _)) = dimensions.split_once(']')
    {
        for (dimension, extent) in symbol.dimensions.iter_mut().zip(dimensions.split(',')) {
            if dimension.upper_bound.is_none() {
                dimension.upper_bound = bounds.get(&extent.trim().to_uppercase()).copied();
            }
        }
    }
}

fn section_at(source: &str, line: usize) -> (String, Option<String>) {
    let masked = super::views::without_literals_and_comments(source);
    let mut section = String::new();
    let mut function = None;
    for raw in masked.lines().take(line.saturating_sub(1)) {
        let raw = raw.trim();
        let upper = raw.to_uppercase();
        match upper.split_whitespace().next().unwrap_or_default() {
            "ΣΤΑΘΕΡΕΣ" | "ΜΕΤΑΒΛΗΤΕΣ" | "ΑΡΧΗ" => section = upper,
            "ΣΥΝΑΡΤΗΣΗ" => {
                function = raw
                    .split_once(char::is_whitespace)
                    .map(|(_, rest)| super::completion::identifier_at_start(rest).to_uppercase());
                section.clear();
            }
            "ΔΙΑΔΙΚΑΣΙΑ"
            | "ΠΡΟΓΡΑΜΜΑ"
            | "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"
            | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"
            | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ" => {
                function = None;
                section.clear();
            }
            _ => {}
        }
    }
    (section, function)
}

pub(crate) fn profile_adapter(
    source: &str,
    line: usize,
    is_cancelled: &dyn Fn() -> bool,
) -> SourceLineAnalysisOutcome {
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let diagnostics = super::diagnostics::analyze(source);
    if is_cancelled() {
        return SourceLineAnalysisOutcome::Cancelled;
    }
    let raw = super::views::source_line_code(source, line);
    let logical = logical_statement(source, line).unwrap_or_default();
    let code = logical.trim();
    let word = code
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_end_matches(':')
        .to_uppercase();
    let (section, function) = section_at(source, line);
    let mut analysis = SourceLineAnalysis {
        line,
        column: raw.chars().take_while(|c| c.is_whitespace()).count() + 1,
        construct: SourceConstruct::Other,
        name: Some(word.clone()),
        return_type: None,
        parameters: Vec::new(),
        variables: Vec::new(),
        call: None,
    };
    use SourceConstruct::*;
    analysis.construct = match word.as_str() {
        "ΠΡΟΓΡΑΜΜΑ"
        | "ΣΤΑΘΕΡΕΣ"
        | "ΜΕΤΑΒΛΗΤΕΣ"
        | "ΑΡΧΗ"
        | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
        | "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ"
        | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => Program,
        "ΣΥΝΑΡΤΗΣΗ" | "ΔΙΑΔΙΚΑΣΙΑ" => {
            if let Some((_, rest)) = code.split_once(char::is_whitespace) {
                analysis.name = Some(super::completion::identifier_at_start(rest).to_owned());
                if let Some((_, tail)) = rest.split_once('(')
                    && let Some((params, suffix)) = tail.split_once(')')
                {
                    analysis.parameters =
                        params.split(',').filter_map(|p| symbol(p, "?")).collect();
                    analysis.return_type =
                        suffix.trim().strip_prefix(':').map(|s| s.trim().to_owned());
                    let declaration_end = source
                        .lines()
                        .enumerate()
                        .skip(line)
                        .find(|(_, s)| {
                            super::views::source_line_code(s, 1).trim().to_uppercase() == "ΑΡΧΗ"
                        })
                        .map_or(line, |(index, _)| index + 1);
                    let bounds = constant_bounds(source, declaration_end);
                    let masked = super::views::without_literals_and_comments(source);
                    for (_, declaration) in super::views::logical_lines(&masked)
                        .into_iter()
                        .filter(|(index, _)| *index >= line)
                        .take_while(|(_, text)| text.to_uppercase() != "ΑΡΧΗ")
                    {
                        if let Some((kind, names)) = declaration.split_once(':')
                            && matches!(
                                kind.trim().to_uppercase().as_str(),
                                "ΑΚΕΡΑΙΕΣ" | "ΠΡΑΓΜΑΤΙΚΕΣ" | "ΧΑΡΑΚΤΗΡΕΣ" | "ΛΟΓΙΚΕΣ"
                            )
                        {
                            for name in super::completion::declarations(names) {
                                if let Some(mut item) = symbol(name, kind)
                                    && let Some(parameter) = analysis
                                        .parameters
                                        .iter_mut()
                                        .find(|p| p.name.to_uppercase() == item.name.to_uppercase())
                                {
                                    resolve_bounds(&mut item, name, &bounds);
                                    *parameter = item;
                                }
                            }
                        }
                    }
                }
            }
            if word == "ΣΥΝΑΡΤΗΣΗ" {
                Function
            } else {
                Procedure
            }
        }
        "ΑΚΕΡΑΙΕΣ" | "ΠΡΑΓΜΑΤΙΚΕΣ" | "ΧΑΡΑΚΤΗΡΕΣ" | "ΛΟΓΙΚΕΣ" =>
        {
            if let Some((kind, rest)) = code.split_once(':') {
                let bounds = constant_bounds(source, line);
                analysis.variables = super::completion::declarations(rest)
                    .into_iter()
                    .filter_map(|n| {
                        let mut item = symbol(n, kind)?;
                        resolve_bounds(&mut item, n, &bounds);
                        Some(item)
                    })
                    .collect();
            }
            VariableDeclaration
        }
        "ΓΡΑΨΕ" => Output,
        "ΔΙΑΒΑΣΕ" => Input,
        "ΑΝ" | "ΑΛΛΙΩΣ_ΑΝ" | "ΑΛΛΙΩΣ" | "ΤΕΛΟΣ_ΑΝ" | "ΕΠΙΛΕΞΕ" | "ΠΕΡΙΠΤΩΣΗ" | "ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ" => {
            Decision
        }
        "ΟΣΟ" | "ΓΙΑ" | "ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ" | "ΜΕΧΡΙΣ_ΟΤΟΥ" | "ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ" => {
            Loop
        }
        "ΚΑΛΕΣΕ" => Call,
        _ if section == "ΣΤΑΘΕΡΕΣ" && code.contains('=') => {
            if let Some((name, value)) = code.split_once('=')
                && let Some(mut item) = symbol(name, "?")
            {
                item.is_constant = true;
                item.initializer = Some(value.trim().to_owned());
                analysis.variables.push(item);
            }
            VariableDeclaration
        }
        _ if code.contains("<-") => {
            let (target, _) = code.split_once("<-").unwrap();
            analysis.name = Some(target.trim().to_owned());
            if function
                .as_ref()
                .is_some_and(|f| *f == target.trim().to_uppercase())
            {
                Return
            } else {
                Assignment
            }
        }
        _ => {
            analysis.name = None;
            Unrecognized
        }
    };
    let analysis = (analysis.construct != Unrecognized).then_some(analysis);
    SourceLineAnalysisOutcome::Complete {
        analysis,
        diagnostics,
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
            panic!("missing analysis")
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
