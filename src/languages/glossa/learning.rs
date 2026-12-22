use crate::languages::model::{
    SourceConstruct, SourceDimension, SourceLineAnalysis, SourceLineAnalysisOutcome, SourceSymbol,
};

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
    global.extend(local);
    global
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
    let code = raw.trim();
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
                    let bounds = constant_bounds(source, line);
                    for declaration in source.lines().skip(line).take_while(|s| {
                        super::views::source_line_code(s, 1).trim().to_uppercase() != "ΑΡΧΗ"
                    }) {
                        let declaration = declaration.split('!').next().unwrap_or_default();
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
    fn recognizes_constants_arrays_and_function_result() {
        let s = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: a[3, 2], b\nΑΡΧΗ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(x): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nf <- x\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ";
        assert!(analyze(s, 3).variables[0].is_constant);
        assert_eq!(analyze(s, 5).variables[0].dimensions.len(), 2);
        assert_eq!(analyze(s, 12).construct, SourceConstruct::Return);
    }
}
