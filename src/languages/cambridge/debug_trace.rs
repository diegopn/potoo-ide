use crate::features::execution::{ControlAction, DebugPauseReason, STOP_SENTINEL, WorkerIo};

const MAX_CAPTURED_VALUES: usize = 128;

pub(super) struct Trace {
    prefix: String,
    location: Option<(usize, usize)>,
    variables: Vec<(String, String)>,
    scopes: Vec<Vec<String>>,
    truncated: Vec<bool>,
}

impl Trace {
    /// Add host-visible trace statements to a restricted, line-oriented program.
    /// Reject constructs whose scopes or control flow cannot be preserved.
    pub(super) fn instrument(source: &str) -> Result<(String, Self), String> {
        if source.len() > 256 * 1024 {
            return Err("O programa excede o limite da depuração Cambridge.".to_owned());
        }
        let prefix = (0..1024)
            .map(|index| format!("__potoo_trace_{index}_"))
            .find(|prefix| !source.contains(prefix))
            .ok_or("Não foi possível preparar a depuração Cambridge.")?;
        let lines: Vec<&str> = source.lines().collect();
        let (class_fields, class_structure, class_at) = class_scopes(&lines)?;
        let record_views = RecordViews::from_source(&lines);
        // Declarations are initialized by the interpreter when entering a frame.
        // Collect them before emitting traces, including declarations below a call.
        let mut globals = Vec::new();
        let mut routines = Vec::<Vec<String>>::new();
        let mut routine_at = vec![None; lines.len()];
        let mut current = None;
        let mut in_type = false;
        let mut main_depth = 0usize;
        for (index, line) in lines.iter().enumerate() {
            let body = member(code(line).trim());
            let upper = body.to_ascii_uppercase();
            if class_structure[index]
                && !upper.starts_with("FUNCTION ")
                && !upper.starts_with("PROCEDURE ")
            {
                continue;
            }
            if in_type {
                if upper == "ENDTYPE" {
                    in_type = false;
                }
                continue;
            }
            if upper.starts_with("TYPE ") {
                in_type = !body.contains('=');
                continue;
            }
            if upper.starts_with("FUNCTION ") || upper.starts_with("PROCEDURE ") {
                if current.is_some() {
                    return Err(unsupported(index + 1));
                }
                let (Some(open), Some(close)) = (body.find('('), body.rfind(')')) else {
                    return Err(unsupported(index + 1));
                };
                if open >= close {
                    return Err(unsupported(index + 1));
                }
                let mut names = Vec::new();
                for parameter in split_parameters(&body[open + 1..close]) {
                    let parameter = parameter.trim();
                    if parameter.is_empty() {
                        continue;
                    }
                    let parameter = strip_word(parameter, "BYREF ")
                        .or_else(|| strip_word(parameter, "BYVAL "))
                        .unwrap_or(parameter);
                    let Some((name, _)) = parameter.split_once(':') else {
                        return Err(unsupported(index + 1));
                    };
                    let name = name.trim();
                    if !identifier(name) {
                        return Err(unsupported(index + 1));
                    }
                    add_name(&mut names, name);
                }
                if let Some(class) = &class_at[index] {
                    if let Some(fields) = class_fields.get(class) {
                        for name in fields {
                            add_name(&mut names, name);
                        }
                    }
                }
                current = Some(routines.len());
                routines.push(names);
            }
            routine_at[index] = current;
            let declared = declaration(body);
            let constant = strip_word(body, "CONSTANT ")
                .and_then(|rest| rest.split_once('='))
                .map(|(name, _)| name.trim())
                .or_else(|| {
                    strip_word(body, "DEFINE ")
                        .and_then(|rest| rest.split_once('('))
                        .map(|(name, _)| name.trim())
                })
                .filter(|name| identifier(name));
            if let Some(name) = declared.or(constant) {
                if let Some(routine) = current {
                    add_name(&mut routines[routine], name);
                } else if main_depth == 0 || constant.is_some() {
                    add_name(&mut globals, name);
                }
            }
            if current.is_none() {
                match upper.split_whitespace().next().unwrap_or("") {
                    "IF" | "FOR" | "WHILE" | "REPEAT" | "CASE" => main_depth += 1,
                    "ENDIF" | "NEXT" | "ENDWHILE" | "UNTIL" | "ENDCASE" => {
                        main_depth = main_depth.saturating_sub(1)
                    }
                    _ => (),
                }
            }
            if matches!(upper.as_str(), "ENDFUNCTION" | "ENDPROCEDURE") {
                current = None;
            }
        }
        let mut scopes = vec![Vec::new(); lines.len() + 1];
        let mut truncated = vec![false; lines.len() + 1];
        let mut result = String::new();
        let mut in_type = false;
        let mut case_depth = 0usize;
        let mut conditional_names = Vec::<String>::new();
        let mut saved_names = Vec::<Vec<String>>::new();
        for (index, line) in lines.iter().enumerate() {
            let body = code(line).trim();
            let upper = body.to_ascii_uppercase();
            let word = upper.split_whitespace().next().unwrap_or("");
            let column = line.chars().take_while(|c| c.is_whitespace()).count() + 1;
            let main = routine_at[index].is_none() && !class_structure[index];
            if main && matches!(word, "ELSE" | "ENDIF" | "NEXT" | "ENDWHILE" | "ENDCASE") {
                if let Some(saved) = saved_names.last() {
                    conditional_names = saved.clone();
                }
                if word != "ELSE" {
                    saved_names.pop();
                }
            }
            if in_type {
                if upper == "ENDTYPE" {
                    in_type = false;
                }
                result.push_str(line);
                result.push('\n');
                continue;
            }
            if upper.starts_with("TYPE ") {
                in_type = !body.contains('=');
            }
            let structural = class_structure[index]
                || body.is_empty()
                || matches!(
                    word,
                    "DECLARE"
                        | "CONSTANT"
                        | "DEFINE"
                        | "TYPE"
                        | "FUNCTION"
                        | "PROCEDURE"
                        | "ENDFUNCTION"
                        | "ENDPROCEDURE"
                        | "ELSE"
                        | "ENDIF"
                        | "NEXT"
                        | "ENDWHILE"
                        | "ENDCASE"
                );
            if word == "ENDCASE" {
                case_depth = case_depth.saturating_sub(1);
            }
            if structural {
                if main
                    && word == "DECLARE"
                    && !saved_names.is_empty()
                    && let Some(name) = declaration(body)
                {
                    add_name(&mut conditional_names, name);
                }
                result.push_str(line);
                result.push('\n');
                continue;
            }
            // CASE labels must stay immediately after CASE OF or the previous arm.
            let arm = case_depth > 0
                && body.split_once(':').is_some_and(|(label, _)| {
                    !label.contains(['"', '\'']) && !label.contains("<-") && !label.contains('←')
                });
            let (label, statement) = if arm {
                if main && let Some(saved) = saved_names.last() {
                    conditional_names = saved.clone();
                }
                let (label, rest) = body.split_once(':').unwrap();
                result.push_str(label);
                result.push_str(":\n");
                (Some(label), rest.trim())
            } else {
                (None, body)
            };
            if statement.is_empty() {
                if label.is_none() {
                    result.push_str(line);
                    result.push('\n');
                }
                continue;
            }
            let statement_upper = statement.to_ascii_uppercase();
            let statement_word = statement_upper.split_whitespace().next().unwrap_or("");
            let supported = matches!(
                statement_word,
                "INPUT"
                    | "OUTPUT"
                    | "IF"
                    | "FOR"
                    | "WHILE"
                    | "REPEAT"
                    | "UNTIL"
                    | "CASE"
                    | "CALL"
                    | "RETURN"
                    | "OPENFILE"
                    | "READFILE"
                    | "WRITEFILE"
                    | "CLOSEFILE"
                    | "SEEK"
                    | "GETRECORD"
                    | "PUTRECORD"
            ) || statement.contains("<-")
                || statement.contains('←')
                || statement_upper.starts_with("SUPER.")
                || statement.contains('.') && statement.contains('(');
            if !supported {
                return Err(unsupported(index + 1));
            }
            let mut names = routine_at[index]
                .map(|r| routines[r].clone())
                .unwrap_or_default();
            for name in &globals {
                add_name(&mut names, name);
            }
            if main {
                for name in &conditional_names {
                    add_name(&mut names, name);
                }
            }
            let (values, omitted) = record_views.expand(&names, class_at[index].as_deref());
            let aliases = record_views.pointer_aliases(&values);
            names = values.into_iter().map(|(name, _)| name).collect();
            truncated[index + 1] = omitted;
            scopes[index + 1] = names.clone();
            result.push_str(&format!("OUTPUT \"{prefix}B{}:{column}\"\n", index + 1));
            for (number, name) in names.iter().enumerate() {
                result.push_str(&format!("OUTPUT \"{prefix}V{number}:\", {name}\n"));
            }
            for (pointer, target) in aliases {
                result.push_str(&format!(
                    "OUTPUT \"{prefix}A{pointer}:{target}:\", {} = ^{}\n",
                    names[pointer], names[target]
                ));
            }
            result.push_str(&format!("OUTPUT \"{prefix}S\"\n"));
            if label.is_some() {
                result.push_str(statement);
            } else {
                result.push_str(line);
            }
            result.push('\n');
            if statement_word == "CASE" {
                case_depth += 1;
            }
            if main {
                match statement_word {
                    "IF" | "FOR" | "WHILE" | "REPEAT" | "CASE" => {
                        saved_names.push(conditional_names.clone())
                    }
                    "UNTIL" => {
                        if let Some(saved) = saved_names.pop() {
                            conditional_names = saved;
                        }
                    }
                    _ => (),
                }
            }
            if result.len() > 4 * 1024 * 1024 {
                return Err("O programa excede o limite da depuração Cambridge.".to_owned());
            }
        }
        Ok((
            result,
            Self {
                prefix,
                location: None,
                variables: Vec::new(),
                scopes,
                truncated,
            },
        ))
    }

    pub(super) fn output(&mut self, text: &str, io: &mut WorkerIo) -> Result<bool, String> {
        let Some(frame) = text.strip_prefix(&self.prefix) else {
            return Ok(false);
        };
        if let Some(location) = frame.strip_prefix('B') {
            let (line, column) = location.split_once(':').ok_or("trace inválido")?;
            self.location = Some((
                line.parse().map_err(|_| "trace inválido")?,
                column.parse().map_err(|_| "trace inválido")?,
            ));
            self.variables.clear();
        } else if let Some(value) = frame.strip_prefix('V') {
            let (index, value) = value.split_once(':').ok_or("trace inválido")?;
            let index: usize = index.parse().map_err(|_| "trace inválido")?;
            let line = self.location.ok_or("trace inválido")?.0;
            let name = self
                .scopes
                .get(line)
                .and_then(|scope| scope.get(index))
                .ok_or("trace inválido")?;
            self.variables.push((name.clone(), value.to_owned()));
        } else if let Some(alias) = frame.strip_prefix('A') {
            let mut parts = alias.split(':');
            let pointer: usize = parts
                .next()
                .ok_or("trace inválido")?
                .parse()
                .map_err(|_| "trace inválido")?;
            let target: usize = parts
                .next()
                .ok_or("trace inválido")?
                .parse()
                .map_err(|_| "trace inválido")?;
            let equal = parts.next().ok_or("trace inválido")?;
            if parts.next().is_some() || !matches!(equal, "TRUE" | "FALSE") {
                return Err("trace inválido".to_owned());
            }
            if equal == "TRUE" {
                let target = self
                    .variables
                    .get(target)
                    .ok_or("trace inválido")?
                    .0
                    .clone();
                let value = &mut self.variables.get_mut(pointer).ok_or("trace inválido")?.1;
                if value == "<pointer>" {
                    *value = format!("<pointer: {target}>");
                }
            }
        } else if frame == "S" {
            let (line, column) = self.location.take().ok_or("trace inválido")?;
            if io.poll_stop() {
                io.stopped = true;
                return Err(STOP_SENTINEL.to_owned());
            }
            if io.debugging {
                let mut variables = std::mem::take(&mut self.variables);
                if self.truncated.get(line).copied().unwrap_or(false) {
                    variables.push(("…".into(), "…".into()));
                }
                let snapshot = WorkerIo::execution_snapshot(
                    line,
                    column,
                    variables,
                    Some(DebugPauseReason::Step),
                );
                match io.await_action(snapshot)? {
                    ControlAction::Step => (),
                    ControlAction::Continue => io.debugging = false,
                    ControlAction::Stop => {
                        io.stopped = true;
                        return Err(STOP_SENTINEL.to_owned());
                    }
                }
            }
        } else {
            return Err("trace inválido".to_owned());
        }
        Ok(true)
    }
}

// Fields have static types and are initialized with their containing value.
struct FieldView {
    name: String,
    ty: String,
    private_owner: Option<String>,
}

struct RecordViews {
    fields: std::collections::HashMap<String, Vec<FieldView>>,
    parents: std::collections::HashMap<String, String>,
    types: std::collections::HashMap<String, Option<String>>,
    pointers: std::collections::HashMap<String, String>,
}

impl RecordViews {
    fn from_source(lines: &[&str]) -> Self {
        use std::collections::HashMap;
        let mut fields = HashMap::<String, Vec<FieldView>>::new();
        let mut parents = HashMap::new();
        let mut pointers = HashMap::new();
        let mut types = HashMap::<String, Option<String>>::new();
        let mut record = None;
        let mut class: Option<String> = None;
        let mut in_method = false;
        let register = |types: &mut HashMap<String, Option<String>>, name: &str, ty: &str| {
            if !identifier(name) {
                return;
            }
            let ty = ty.trim().to_ascii_lowercase();
            types
                .entry(name.to_ascii_lowercase())
                .and_modify(|previous| {
                    if previous.as_ref() != Some(&ty) {
                        *previous = None;
                    }
                })
                .or_insert(Some(ty));
        };
        for line in lines {
            let original = code(line).trim();
            let body = member(original);
            if let Some(header) = strip_word(original, "CLASS ") {
                let parts: Vec<_> = header.split_whitespace().collect();
                if let Some(name) = parts.first() {
                    let name = name.to_ascii_lowercase();
                    if parts.len() == 3 && parts[1].eq_ignore_ascii_case("INHERITS") {
                        parents.insert(name.clone(), parts[2].to_ascii_lowercase());
                    }
                    class = Some(name);
                }
                continue;
            }
            if original.eq_ignore_ascii_case("ENDCLASS") {
                class = None;
                in_method = false;
                continue;
            }
            let routine =
                strip_word(body, "FUNCTION ").is_some() || strip_word(body, "PROCEDURE ").is_some();
            if class.is_some() && routine {
                in_method = true;
            }
            if class.is_some()
                && (body.eq_ignore_ascii_case("ENDFUNCTION")
                    || body.eq_ignore_ascii_case("ENDPROCEDURE"))
            {
                in_method = false;
                continue;
            }
            if let Some(owner) = &class
                && !in_method
            {
                let field = strip_word(body, "DECLARE ").unwrap_or(body);
                if let Some((name, ty)) = field.split_once(':')
                    && identifier(name.trim())
                {
                    fields.entry(owner.clone()).or_default().push(FieldView {
                        name: name.trim().to_owned(),
                        ty: ty.trim().to_ascii_lowercase(),
                        private_owner: strip_word(original, "PRIVATE ").map(|_| owner.clone()),
                    });
                }
                continue;
            }
            if let Some(name) = strip_word(body, "TYPE ") {
                if let Some((name, ty)) = name.split_once('=')
                    && let Some(target) = ty.trim().strip_prefix('^')
                    && identifier(target.trim())
                {
                    pointers.insert(
                        name.trim().to_ascii_lowercase(),
                        target.trim().to_ascii_lowercase(),
                    );
                }
                if !name.contains('=') {
                    record = Some(name.trim().to_ascii_lowercase());
                }
                continue;
            }
            if body.eq_ignore_ascii_case("ENDTYPE") {
                record = None;
                continue;
            }
            if let Some(rest) = strip_word(body, "DECLARE ")
                && let Some((name, ty)) = rest.split_once(':')
            {
                let (name, ty) = (name.trim(), ty.trim());
                if let Some(record) = &record {
                    fields.entry(record.clone()).or_default().push(FieldView {
                        name: name.to_owned(),
                        ty: ty.to_ascii_lowercase(),
                        private_owner: None,
                    });
                } else {
                    register(&mut types, name, ty);
                }
            }
            if let Some(rest) = strip_word(body, "CONSTANT ")
                && let Some((name, _)) = rest.split_once('=')
            {
                types.insert(name.trim().to_ascii_lowercase(), None);
            }
            if strip_word(body, "FUNCTION ").is_some() || strip_word(body, "PROCEDURE ").is_some() {
                if let (Some(open), Some(close)) = (body.find('('), body.rfind(')'))
                    && open < close
                {
                    for param in split_parameters(&body[open + 1..close]) {
                        let param = strip_word(param.trim(), "BYREF ")
                            .or_else(|| strip_word(param.trim(), "BYVAL "))
                            .unwrap_or(param.trim());
                        if let Some((name, ty)) = param.split_once(':') {
                            register(&mut types, name.trim(), ty);
                        }
                    }
                }
            }
        }
        Self {
            fields,
            parents,
            types,
            pointers,
        }
    }

    // Compare addresses of visible variables of the declared target type.
    // Dereferencing an expired pointer would interrupt execution.
    fn pointer_aliases(&self, values: &[(String, String)]) -> Vec<(usize, usize)> {
        let mut aliases = Vec::new();
        for (pointer, (_, ty)) in values.iter().enumerate() {
            let Some(target_type) = self.pointers.get(ty) else {
                continue;
            };
            for (target, (_, candidate_type)) in values.iter().enumerate() {
                if candidate_type == target_type {
                    aliases.push((pointer, target));
                    if aliases.len() >= 64 {
                        return aliases;
                    }
                }
            }
        }
        aliases
    }

    fn expand(
        &self,
        names: &[String],
        current_class: Option<&str>,
    ) -> (Vec<(String, String)>, bool) {
        fn append_value(
            views: &RecordViews,
            out: &mut Vec<(String, String)>,
            truncated: &mut bool,
            name: &str,
            ty: &str,
            current_class: Option<&str>,
            depth: usize,
        ) {
            if depth >= 8 || out.len() >= MAX_CAPTURED_VALUES {
                *truncated = true;
                return;
            }
            // Printing an entire array or record can copy an arbitrarily large
            // value and can expose nested members. Expand only bounded arrays.
            if let Some((bounds, element)) = array_type(ty) {
                if matches!(element, "integer" | "real" | "boolean" | "char" | "string") {
                    out.push((name.to_owned(), ty.to_owned()));
                }
                fn indices(
                    bounds: &[(i64, i64)],
                    index: usize,
                    parts: &mut Vec<String>,
                    out: &mut Vec<String>,
                ) {
                    if index == bounds.len() {
                        out.push(parts.join(","));
                        return;
                    }
                    let (low, high) = bounds[index];
                    for n in low..=high {
                        parts.push(n.to_string());
                        indices(bounds, index + 1, parts, out);
                        parts.pop();
                    }
                }
                let mut positions = Vec::new();
                indices(&bounds, 0, &mut Vec::new(), &mut positions);
                for position in positions {
                    append_value(
                        views,
                        out,
                        truncated,
                        &format!("{name}[{position}]"),
                        element,
                        current_class,
                        depth + 1,
                    );
                }
                return;
            }
            if ty.starts_with("array[") {
                *truncated = true;
                return;
            }
            if !views.fields.contains_key(ty) && !views.parents.contains_key(ty) {
                out.push((name.to_owned(), ty.to_owned()));
                return;
            }
            let mut lineage = Vec::new();
            let mut owner = Some(ty);
            while let Some(ty) = owner {
                if lineage.len() >= 32 || lineage.contains(&ty) {
                    break;
                }
                lineage.push(ty);
                owner = views.parents.get(ty).map(String::as_str);
            }
            for ty in lineage.into_iter().rev() {
                for field in views.fields.get(ty).into_iter().flatten() {
                    if field.private_owner.as_deref().is_some_and(|owner| {
                        !current_class.is_some_and(|class| class.eq_ignore_ascii_case(owner))
                    }) {
                        continue;
                    }
                    if out.len() >= MAX_CAPTURED_VALUES {
                        *truncated = true;
                        break;
                    }
                    let field_name = format!("{name}.{}", field.name);
                    append_value(
                        views,
                        out,
                        truncated,
                        &field_name,
                        &field.ty,
                        current_class,
                        depth + 1,
                    );
                }
            }
        }
        let mut out = Vec::new();
        let mut truncated = false;
        for name in names {
            if out.len() >= MAX_CAPTURED_VALUES {
                truncated = true;
                break;
            }
            if let Some(ty) = self
                .types
                .get(&name.to_ascii_lowercase())
                .and_then(Option::as_deref)
            {
                append_value(self, &mut out, &mut truncated, name, ty, current_class, 0);
            } else {
                out.push((name.clone(), String::new()));
            }
        }
        (out, truncated)
    }
}

// Only literal bounds accepted by the interpreter are considered. Keep the
// number of emitted elements bounded before enumerating any indices.
fn array_type(ty: &str) -> Option<(Vec<(i64, i64)>, &str)> {
    let rest = ty.strip_prefix("array[")?;
    let (bounds, rest) = rest.split_once(']')?;
    let element = rest.trim().strip_prefix("of ")?.trim();
    let mut result = Vec::new();
    let mut count = 1_u64;
    for bound in bounds.split(',') {
        let (low, high) = bound.split_once(':')?;
        let (low, high): (i64, i64) = (low.trim().parse().ok()?, high.trim().parse().ok()?);
        let width = u64::try_from(i128::from(high) - i128::from(low) + 1).ok()?;
        count = count.checked_mul(width)?;
        if width == 0 || count > 32 || result.len() >= 8 {
            return None;
        }
        result.push((low, high));
    }
    Some((result, element))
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

// Class fields are visible in method frames according to their declared visibility.
type ClassScopes = (
    std::collections::HashMap<String, Vec<String>>,
    Vec<bool>,
    Vec<Option<String>>,
);

fn class_scopes(lines: &[&str]) -> Result<ClassScopes, String> {
    use std::collections::HashMap;
    let mut visible = HashMap::<String, Vec<String>>::new();
    let mut public = HashMap::<String, Vec<String>>::new();
    let mut structure = vec![false; lines.len()];
    let mut at = vec![None; lines.len()];
    let mut class: Option<String> = None;
    let mut method = false;
    for (index, line) in lines.iter().enumerate() {
        let text = code(line).trim();
        if text.is_empty() {
            continue;
        }
        let upper = text.to_ascii_uppercase();
        if let Some(header) = strip_word(text, "CLASS ") {
            let parts: Vec<&str> = header.split_whitespace().collect();
            let Some(name) = parts.first() else {
                return Err(unsupported(index + 1));
            };
            let name = name.to_ascii_lowercase();
            let parent = parts.get(2).map(|p| p.to_ascii_lowercase());
            let inherited = parent
                .as_ref()
                .and_then(|p| public.get(p))
                .cloned()
                .unwrap_or_default();
            visible.insert(name.clone(), inherited.clone());
            public.insert(name.clone(), inherited);
            class = Some(name);
            structure[index] = true;
            continue;
        }
        let Some(owner) = class.as_ref() else {
            continue;
        };
        if upper == "ENDCLASS" {
            structure[index] = true;
            class = None;
            continue;
        }
        at[index] = Some(owner.clone());
        let content = member(text);
        let member_upper = content.to_ascii_uppercase();
        if !method
            && (member_upper.starts_with("FUNCTION ") || member_upper.starts_with("PROCEDURE "))
        {
            structure[index] = true;
            method = true;
        } else if method {
            if matches!(member_upper.as_str(), "ENDFUNCTION" | "ENDPROCEDURE") {
                method = false;
            }
        } else {
            structure[index] = true;
            let field = strip_word(content, "DECLARE ").unwrap_or(content);
            let Some((name, _)) = field.split_once(':') else {
                return Err(unsupported(index + 1));
            };
            let name = name.trim();
            if !identifier(name) {
                return Err(unsupported(index + 1));
            }
            add_name(visible.get_mut(owner).unwrap(), name);
            if strip_word(text, "PRIVATE ").is_none() {
                add_name(public.get_mut(owner).unwrap(), name);
            }
        }
    }
    Ok((visible, structure, at))
}

fn add_name(names: &mut Vec<String>, name: &str) {
    if !names
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(name))
    {
        names.push(name.to_owned());
    }
}

fn declaration(body: &str) -> Option<&str> {
    let rest = body
        .get(..8)
        .filter(|prefix| prefix.eq_ignore_ascii_case("DECLARE "))?;
    let (name, _) = body[rest.len()..].split_once(':')?;
    let name = name.trim();
    identifier(name).then_some(name)
}

pub(super) fn split_parameters(text: &str) -> Vec<&str> {
    let mut depth = 0usize;
    let mut start = 0;
    let mut parts = Vec::new();
    for (index, ch) in text.char_indices() {
        match ch {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..index]);
                start = index + 1;
            }
            _ => (),
        }
    }
    parts.push(&text[start..]);
    parts
}

pub(super) fn code(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut quote = None;
    let mut index = 0;
    while index + 1 < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            if quote == Some(byte) && bytes[index + 1] == byte {
                index += 2;
                continue;
            }
            if quote == Some(byte) {
                quote = None;
            } else if quote.is_none() {
                quote = Some(byte);
            }
        } else if quote.is_none() && byte == b'/' && bytes[index + 1] == b'/' {
            return &line[..index];
        }
        index += 1;
    }
    line
}

fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn unsupported(line: usize) -> String {
    format!(
        "Depuração Cambridge indisponível nesta construção (linha {line}). Use Executar para o programa completo."
    )
}

#[cfg(test)]
mod tests {
    use super::{RecordViews, array_type};

    #[test]
    fn array_expansion_is_bounded_and_keeps_declared_indices() {
        assert!(array_type("array[1:33] of row").is_none());
        assert!(array_type("array[1:8,1:5] of row").is_none());
        assert!(array_type("array[2:1] of row").is_none());
        let lines = [
            "TYPE Row",
            "DECLARE score : INTEGER",
            "ENDTYPE",
            "DECLARE rows : ARRAY[-1:0,2:3] OF Row",
        ];
        let views = RecordViews::from_source(&lines);
        assert_eq!(
            views
                .expand(&["rows".into()], None)
                .0
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>(),
            [
                "rows[-1,2].score",
                "rows[-1,3].score",
                "rows[0,2].score",
                "rows[0,3].score"
            ]
        );
    }

    #[test]
    fn pointer_candidates_include_typed_visible_fields_and_array_elements() {
        let lines = [
            "TYPE IntPointer = ^INTEGER",
            "TYPE Row",
            "DECLARE score : INTEGER",
            "DECLARE link : IntPointer",
            "ENDTYPE",
            "DECLARE rows : ARRAY[1:2] OF Row",
            "DECLARE pointer : IntPointer",
        ];
        let views = RecordViews::from_source(&lines);
        let (values, truncated) = views.expand(&["rows".into(), "pointer".into()], None);
        assert!(!truncated);
        let aliases = views.pointer_aliases(&values);
        assert!(
            aliases
                .iter()
                .any(|&(p, t)| { values[p].0 == "rows[1].link" && values[t].0 == "rows[2].score" })
        );
        assert!(
            aliases
                .iter()
                .any(|&(p, t)| { values[p].0 == "pointer" && values[t].0 == "rows[1].score" })
        );
    }

    #[test]
    fn capture_limits_report_omissions_without_rejecting_the_trace() {
        let lines = ["DECLARE large : ARRAY[1:100] OF INTEGER"];
        let views = RecordViews::from_source(&lines);
        let names: Vec<_> = (0..130).map(|n| format!("x{n}")).collect();
        let (values, truncated) = views.expand(&names, None);
        assert_eq!(values.len(), super::MAX_CAPTURED_VALUES);
        assert!(truncated);
        assert!(views.expand(&["large".into()], None).1);
    }
}
