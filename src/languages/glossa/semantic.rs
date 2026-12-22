// Conservative checks over successfully parsed source. Unknown expression types are
// deliberately left to execution.
use crate::languages::model::{SourceDiagnostic, SourceDiagnosticKind};
use std::collections::HashMap;

#[derive(Clone, Debug)]
struct Token {
    text: String,
    line: usize,
    column: usize,
    word: bool,
}

fn lines(source: &str) -> Vec<Vec<Token>> {
    let mut result: Vec<Vec<Token>> = Vec::new();
    for (line, raw) in source.lines().enumerate() {
        let chars: Vec<char> = raw.chars().collect();
        let mut i = 0;
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let continuation = chars.get(i) == Some(&'&');
        if continuation {
            i += 1;
        }
        if !continuation || result.is_empty() {
            result.push(Vec::new());
        }
        let tokens = result.last_mut().unwrap();
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '!' {
                break;
            }
            let start = i;
            i += 1;
            let word = c.is_alphabetic();
            if c == '\'' {
                while i < chars.len() {
                    if chars[i] == '\'' {
                        i += 1;
                        if chars.get(i) == Some(&'\'') {
                            i += 1;
                        } else {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            } else if word {
                while i < chars.len()
                    && (chars[i].is_alphanumeric()
                        || chars[i] == '_'
                        || matches!(chars[i] as u32, 0x300..=0x36f))
                {
                    i += 1;
                }
            } else if c.is_ascii_digit()
                || (c == '.' && chars.get(i).is_some_and(char::is_ascii_digit))
            {
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if c != '.' && chars.get(i) == Some(&'.') {
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            } else if matches!(
                (c, chars.get(i)),
                ('<', Some('-' | '=' | '>')) | ('>', Some('='))
            ) {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            tokens.push(Token {
                text: if word { text.to_uppercase() } else { text },
                line: line + 1,
                column: start + 1,
                word,
            });
        }
    }
    result
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Symbol {
    ty: &'static str,
    dimensions: Vec<Option<i64>>,
    constant: bool,
    value: Option<i64>,
}

#[derive(Default)]
struct Scope {
    symbols: HashMap<String, Symbol>,
}

#[derive(Default)]
struct Routine {
    procedure: bool,
    result: Option<&'static str>,
    params: Vec<String>,
    scope: Scope,
}

fn ty(s: &str) -> Option<&'static str> {
    match s {
        "ΑΚΕΡΑΙΕΣ" | "ΑΚΕΡΑΙΑ" => Some("integer"),
        "ΠΡΑΓΜΑΤΙΚΕΣ" | "ΠΡΑΓΜΑΤΙΚΗ" => Some("real"),
        "ΧΑΡΑΚΤΗΡΕΣ" | "ΧΑΡΑΚΤΗΡΑΣ" => Some("character"),
        "ΛΟΓΙΚΕΣ" | "ΛΟΓΙΚΗ" => Some("logical"),
        _ => None,
    }
}

fn parts(tokens: &[Token]) -> Vec<&[Token]> {
    if tokens.is_empty() {
        return vec![];
    }
    let mut depth = 0i32;
    let mut start = 0;
    let mut out = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        match t.text.as_str() {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            "," if depth == 0 => {
                out.push(&tokens[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&tokens[start..]);
    out
}

fn close(tokens: &[Token], start: usize, left: &str, right: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, t) in tokens.iter().enumerate().skip(start) {
        if t.text == left {
            depth += 1;
        }
        if t.text == right {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn literal(tokens: &[Token]) -> Option<i64> {
    match tokens {
        [t] => t.text.parse().ok(),
        [sign, t] if sign.text == "-" => t.text.parse::<i64>().ok()?.checked_neg(),
        [sign, t] if sign.text == "+" => t.text.parse::<i64>().ok(),
        _ => None,
    }
}

fn issue(out: &mut Vec<SourceDiagnostic>, t: &Token, kind: SourceDiagnosticKind, message: String) {
    if out
        .iter()
        .any(|d| d.line == t.line && d.column == t.column && d.message == message)
    {
        return;
    }
    out.push(SourceDiagnostic::at_line(kind, message, t.line, t.column));
}

fn literal_type(t: &Token) -> Option<&'static str> {
    match t.text.as_str() {
        "ΑΛΗΘΗΣ" | "ΨΕΥΔΗΣ" => Some("logical"),
        s if s.starts_with('\'') => Some("character"),
        s if !t.word && s.parse::<i64>().is_ok() => Some("integer"),
        s if !t.word && s.parse::<f64>().is_ok() => Some("real"),
        _ => None,
    }
}

fn symbol<'a>(name: &str, scope: &'a Scope, global: &'a Scope) -> Option<&'a Symbol> {
    scope
        .symbols
        .get(name)
        .or_else(|| global.symbols.get(name).filter(|s| s.constant))
}

fn atom_type(
    tokens: &[Token],
    scope: &Scope,
    global: &Scope,
    routines: &HashMap<String, Routine>,
) -> Option<&'static str> {
    let first = tokens.first()?;
    if tokens.len() == 1 {
        return literal_type(first).or_else(|| {
            symbol(&first.text, scope, global)
                .filter(|s| s.dimensions.is_empty())
                .map(|s| s.ty)
        });
    }
    if tokens.len() > 1 && matches!(first.text.as_str(), "-" | "+") {
        return atom_type(&tokens[1..], scope, global, routines)
            .filter(|t| matches!(*t, "integer" | "real"));
    }
    if let [whole, comma, fraction] = tokens
        && comma.text == ","
        && whole.line == comma.line
        && comma.line == fraction.line
        && comma.column == whole.column + whole.text.chars().count()
        && fraction.column == comma.column + 1
        && whole.text.parse::<i64>().is_ok()
        && fraction.text.parse::<i64>().is_ok()
    {
        return Some("real");
    }
    if tokens.len() == 2 && matches!(first.text.as_str(), "-" | "+") {
        return literal_type(&tokens[1])
            .or_else(|| {
                symbol(&tokens[1].text, scope, global)
                    .filter(|s| s.dimensions.is_empty())
                    .map(|s| s.ty)
            })
            .filter(|t| matches!(*t, "integer" | "real"));
    }
    if tokens.get(1)?.text == "[" && close(tokens, 1, "[", "]") == Some(tokens.len() - 1) {
        return symbol(&first.text, scope, global).map(|s| s.ty);
    }
    if tokens.get(1)?.text == "(" && close(tokens, 1, "(", ")") == Some(tokens.len() - 1) {
        return routines.get(&first.text).and_then(|r| r.result);
    }
    None
}

pub(super) fn analyze(source: &str) -> Vec<SourceDiagnostic> {
    let lines = lines(source);
    let mut global = Scope::default();
    let mut routines: HashMap<String, Routine> = HashMap::new();
    let mut scopes: Vec<Option<String>> = Vec::new();
    let mut bodies = Vec::new();
    let mut current: Option<String> = None;
    let mut section = "";
    let mut out = Vec::new();
    let mut bounds: HashMap<String, i64> = HashMap::new();
    for tokens in &lines {
        let Some(first) = tokens.first() else {
            scopes.push(current.clone());
            bodies.push(false);
            continue;
        };
        match first.text.as_str() {
            "ΣΥΝΑΡΤΗΣΗ" | "ΔΙΑΔΙΚΑΣΙΑ" => {
                if let Some(name) = tokens.get(1) {
                    let params = if tokens.get(2).is_some_and(|t| t.text == "(") {
                        close(tokens, 2, "(", ")")
                            .map(|end| {
                                parts(&tokens[3..end])
                                    .iter()
                                    .filter_map(|p| p.first().map(|t| t.text.clone()))
                                    .collect()
                            })
                            .unwrap_or_default()
                    } else {
                        vec![]
                    };
                    let result = tokens.iter().skip(2).find_map(|t| ty(&t.text));
                    routines.insert(
                        name.text.clone(),
                        Routine {
                            procedure: first.text == "ΔΙΑΔΙΚΑΣΙΑ",
                            result,
                            params,
                            scope: Scope::default(),
                        },
                    );
                    current = Some(name.text.clone());
                    bounds.clear();
                }
                section = "";
            }
            "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ" | "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ" => {
                current = None;
                section = "";
                bounds.clear();
            }
            "ΠΡΟΓΡΑΜΜΑ" | "ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ" => {
                section = "";
            }
            "ΣΤΑΘΕΡΕΣ" => section = "constants",
            "ΜΕΤΑΒΛΗΤΕΣ" => section = "variables",
            "ΑΡΧΗ" => section = "body",
            _ => {
                let scope = match current.as_ref() {
                    Some(name) => &mut routines.get_mut(name).unwrap().scope,
                    None => &mut global,
                };
                if section == "constants" && tokens.get(1).is_some_and(|t| t.text == "=") {
                    if let Some(ty) = atom_type(
                        &tokens[2..],
                        &Scope::default(),
                        &Scope::default(),
                        &HashMap::new(),
                    ) {
                        scope.symbols.insert(
                            first.text.clone(),
                            Symbol {
                                ty,
                                dimensions: vec![],
                                constant: true,
                                value: literal(&tokens[2..]),
                            },
                        );
                        if let Some(value) = literal(&tokens[2..]) {
                            bounds.insert(first.text.clone(), value);
                        }
                    }
                } else if section == "variables" {
                    if let Some(ty) = ty(&first.text) {
                        if let Some(colon) = tokens.iter().position(|t| t.text == ":") {
                            for part in parts(&tokens[colon + 1..]) {
                                if let Some(name) = part.first() {
                                    let dimensions = if part.get(1).is_some_and(|t| t.text == "[") {
                                        close(part, 1, "[", "]")
                                            .map(|end| {
                                                parts(&part[2..end])
                                                    .iter()
                                                    .map(|p| {
                                                        literal(p).or_else(|| {
                                                            p.first().and_then(|t| {
                                                                bounds.get(&t.text).copied()
                                                            })
                                                        })
                                                    })
                                                    .collect()
                                            })
                                            .unwrap_or_default()
                                    } else {
                                        vec![]
                                    };
                                    scope.symbols.insert(
                                        name.text.clone(),
                                        Symbol {
                                            ty,
                                            dimensions,
                                            constant: false,
                                            value: None,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        scopes.push(current.clone());
        bodies.push(section == "body" && !matches!(first.text.as_str(), "ΑΡΧΗ"));
    }
    // The function name is its result variable inside its own body.
    for (name, routine) in &mut routines {
        if let Some(ty) = routine.result {
            routine.scope.symbols.entry(name.clone()).or_insert(Symbol {
                ty,
                dimensions: vec![],
                constant: false,
                value: None,
            });
        }
    }
    for ((tokens, scope_name), body) in lines.iter().zip(scopes).zip(bodies) {
        if !body || tokens.is_empty() {
            continue;
        }
        let routine = scope_name.as_ref().and_then(|name| routines.get(name));
        let scope = routine.map_or(&global, |r| &r.scope);
        check_body(tokens, scope, &global, &routines, &mut out);
    }
    out.sort_by_key(|d| (d.line, d.column));
    out
}

fn check_body(
    tokens: &[Token],
    scope: &Scope,
    global: &Scope,
    routines: &HashMap<String, Routine>,
    out: &mut Vec<SourceDiagnostic>,
) {
    let reserved = |name: &str| {
        super::LANGUAGE_KEYWORDS
            .iter()
            .any(|s| s.to_uppercase() == name)
    };
    for (i, t) in tokens.iter().enumerate() {
        if !t.word {
            continue;
        }
        if matches!(
            t.text.as_str(),
            "ΗΜ" | "ΣΥΝ" | "ΕΦ" | "Τ_Ρ" | "ΛΟΓ" | "Ε" | "Α_Μ" | "Α_Τ"
        ) && tokens.get(i + 1).is_some_and(|n| n.text == "(")
        {
            if let Some(end) = close(tokens, i + 1, "(", ")")
                && parts(&tokens[i + 2..end]).len() != 1
            {
                issue(
                    out,
                    t,
                    SourceDiagnosticKind::Type,
                    format!("built-in function {} expects one argument", t.text),
                );
            }
            continue;
        }
        if reserved(&t.text) {
            continue;
        }
        let next = tokens.get(i + 1).map(|t| t.text.as_str());
        let procedure_call = i > 0 && tokens[i - 1].text == "ΚΑΛΕΣΕ";
        let call = next == Some("(") || procedure_call;
        if call {
            if let Some(r) = routines.get(&t.text) {
                if procedure_call != r.procedure {
                    issue(
                        out,
                        t,
                        SourceDiagnosticKind::StaticAnalysis,
                        format!(
                            "{} is not a {}",
                            t.text,
                            if procedure_call {
                                "procedure"
                            } else {
                                "function"
                            }
                        ),
                    );
                }
                let args = if next == Some("(") {
                    close(tokens, i + 1, "(", ")").map(|end| parts(&tokens[i + 2..end]))
                } else {
                    Some(vec![])
                };
                if let Some(args) = args {
                    if args.len() != r.params.len() {
                        issue(
                            out,
                            t,
                            SourceDiagnosticKind::StaticAnalysis,
                            format!(
                                "{} expects {} argument(s), received {}",
                                t.text,
                                r.params.len(),
                                args.len()
                            ),
                        );
                    } else {
                        for (arg, param) in args.iter().zip(&r.params) {
                            if let Some(expected) = r.scope.symbols.get(param) {
                                if let [name] = arg
                                    && let Some(actual) = symbol(&name.text, scope, global)
                                    && !actual.dimensions.is_empty()
                                {
                                    if actual.ty != expected.ty
                                        || actual
                                            .dimensions
                                            .iter()
                                            .zip(&expected.dimensions)
                                            .any(|(a, b)| a.is_some() && b.is_some() && a != b)
                                        || actual.dimensions.len() != expected.dimensions.len()
                                    {
                                        issue(
                                            out,
                                            name,
                                            SourceDiagnosticKind::Type,
                                            format!(
                                                "argument shape does not match parameter {param}"
                                            ),
                                        );
                                    }
                                } else if !expected.dimensions.is_empty() {
                                    if atom_type(arg, scope, global, routines).is_some() {
                                        issue(
                                            out,
                                            &arg[0],
                                            SourceDiagnosticKind::Type,
                                            format!(
                                                "argument shape does not match parameter {param}"
                                            ),
                                        );
                                    }
                                } else if let Some(actual) = atom_type(arg, scope, global, routines)
                                    && actual != expected.ty
                                {
                                    issue(
                                        out,
                                        &arg[0],
                                        SourceDiagnosticKind::Type,
                                        format!(
                                            "argument for {param} has type {actual}, expected {}",
                                            expected.ty
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
            } else {
                issue(
                    out,
                    t,
                    SourceDiagnosticKind::StaticAnalysis,
                    format!(
                        "unknown {} {}",
                        if procedure_call {
                            "procedure"
                        } else {
                            "function"
                        },
                        t.text
                    ),
                );
            }
            continue;
        }
        let Some(s) = symbol(&t.text, scope, global) else {
            issue(
                out,
                t,
                SourceDiagnosticKind::StaticAnalysis,
                format!("unknown variable or constant {}", t.text),
            );
            continue;
        };
        let mut after = i + 1;
        if next == Some("[") {
            if let Some(end) = close(tokens, i + 1, "[", "]") {
                let indexes = parts(&tokens[i + 2..end]);
                after = end + 1;
                if s.dimensions.is_empty() {
                    issue(
                        out,
                        t,
                        SourceDiagnosticKind::Type,
                        "a scalar variable cannot be indexed".into(),
                    );
                } else if indexes.len() != s.dimensions.len() {
                    issue(
                        out,
                        t,
                        SourceDiagnosticKind::Type,
                        format!(
                            "expected {} array index(es), received {}",
                            s.dimensions.len(),
                            indexes.len()
                        ),
                    );
                } else {
                    for (index, bound) in indexes.iter().zip(&s.dimensions) {
                        if let Some(value) = literal(index).or_else(|| {
                            if let [name] = index {
                                symbol(&name.text, scope, global)
                                    .filter(|s| s.constant)
                                    .and_then(|s| s.value)
                            } else {
                                None
                            }
                        }) && (value < 1 || bound.is_some_and(|b| value > b))
                        {
                            issue(
                                out,
                                &index[0],
                                SourceDiagnosticKind::StaticAnalysis,
                                format!(
                                    "array index {value} is outside 1..={}",
                                    bound.map_or_else(|| "?".into(), |b| b.to_string())
                                ),
                            );
                        }
                    }
                }
            }
        }
        if tokens.get(after).is_some_and(|t| t.text == "<-") {
            if s.constant {
                issue(
                    out,
                    t,
                    SourceDiagnosticKind::Type,
                    format!("constant {} cannot be assigned", t.text),
                );
            } else if let Some(actual) = atom_type(&tokens[after + 1..], scope, global, routines)
                && actual != s.ty
            {
                issue(
                    out,
                    &tokens[after],
                    SourceDiagnosticKind::Type,
                    format!("value of type {actual} cannot be assigned to {}", s.ty),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::languages::glossa::diagnostics;

    #[test]
    fn reports_scoped_names_types_indexes_and_calls_at_their_locations() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 3\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, a[N]\nΑΡΧΗ\nx <- 'text'\na[4] <- 1\nΓΡΑΨΕ missing\nΚΑΛΕΣΕ Proc()\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ Proc(p)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: p\nΑΡΧΗ\np <- p + 1\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
        let errors = diagnostics::analyze(source);
        assert_eq!(errors.len(), 4, "{errors:?}");
        assert_eq!((errors[0].line, errors[0].column), (7, 3));
        assert!(
            errors[0]
                .message
                .contains("character cannot be assigned to integer")
        );
        assert_eq!((errors[1].line, errors[1].column), (8, 3));
        assert!(errors[1].message.contains("outside 1..=3"));
        assert_eq!((errors[2].line, errors[2].column), (9, 7));
        assert!(errors[2].message.starts_with("unknown variable"));
        assert_eq!((errors[3].line, errors[3].column), (10, 8));
        assert!(errors[3].message.contains("expects 1 argument"));
        for error in &errors {
            assert!(diagnostics::suggestion(&error.message).is_some());
        }
    }

    #[test]
    fn accepts_valid_programs_and_respects_local_scope() {
        assert!(diagnostics::analyze(super::super::examples::SAMPLE).is_empty());
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nN = 2\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x, a[N]\nΑΡΧΗ\nx <- 1\na[1] <- F(x)\nΚΑΛΕΣΕ Proc(a)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΣΥΝΑΡΤΗΣΗ F(p): ΑΚΕΡΑΙΑ\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: p\nΑΡΧΗ\nF <- p + N\nΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ\nΔΙΑΔΙΚΑΣΙΑ Proc(items)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: items[2]\nΑΡΧΗ\nΓΡΑΨΕ items[1]\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
        assert!(
            diagnostics::analyze(source).is_empty(),
            "{:?}",
            diagnostics::analyze(source)
        );
        let invalid = source.replace("ΓΡΑΨΕ items[1]", "ΓΡΑΨΕ x");
        let errors = diagnostics::analyze(&invalid);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("unknown variable"));
    }

    #[test]
    fn ignores_comments_and_strings_and_handles_continuations() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΓΡΑΨΕ 'missing ! x[99]' ! unknown\n& , missing\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        let errors = diagnostics::analyze(source);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!((errors[0].line, errors[0].column), (6, 5));
    }
    #[test]
    fn decimal_constants_and_array_arguments_keep_their_types() {
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΣΤΑΘΕΡΕΣ\nC = 1,25\nΜΕΤΑΒΛΗΤΕΣ\nΠΡΑΓΜΑΤΙΚΕΣ: r\nΑΚΕΡΑΙΕΣ: a[3]\nΑΡΧΗ\nr <- C\nr <- 1,25\nΚΑΛΕΣΕ Proc(a)\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ\nΔΙΑΔΙΚΑΣΙΑ Proc(p)\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: p[2]\nΑΡΧΗ\nΓΡΑΨΕ p[1]\nΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ";
        let errors = diagnostics::analyze(source);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("argument shape"));
    }
}
