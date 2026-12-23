use crate::features::execution::{ControlAction, DebugPauseReason, STOP_SENTINEL, WorkerIo};
use potoo_lse_interpreter::{StoredScalar, StoredValue};
use std::path::PathBuf;
use std::sync::Arc;

pub(super) struct Trace {
    source: Option<(PathBuf, Arc<str>)>,
    prefix: String,
    scopes: Vec<Vec<String>>,
    location: Option<(usize, usize)>,
    values: Vec<(String, String)>,
    pending: Option<usize>,
    pending_store: Option<usize>,
    dynamic_tables: std::collections::HashSet<String>,
    pub(super) skip_newline: bool,
}

impl Trace {
    fn record_value(&mut self, name: String, value: String) {
        if let Some((_, previous)) = self
            .values
            .iter_mut()
            .find(|(n, _)| n.eq_ignore_ascii_case(&name))
        {
            *previous = value;
        } else if self.values.len() < 128 {
            self.values.push((name, value));
        }
    }

    pub(super) fn instrument(source: &str) -> Result<(String, Self), String> {
        let prefix = (0..1024)
            .map(|n| format!("__potoo_lse_trace_{n}_"))
            .find(|prefix| !source.contains(prefix))
            .ok_or("Não foi possível preparar a depuração LSE.")?;
        Self::instrument_with_prefix(source, &prefix)
    }

    pub(super) fn instrument_with_prefix(
        source: &str,
        prefix: &str,
    ) -> Result<(String, Self), String> {
        if source.len() > 256 * 1024 {
            return Err("O programa excede o limite da depuração LSE.".to_owned());
        }
        if prefix.is_empty()
            || prefix.len() > 128
            || !prefix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            || source.contains(prefix)
        {
            return Err("Não foi possível preparar a depuração LSE.".to_owned());
        }
        let prefix = prefix.to_owned();
        let lines: Vec<&str> = source.lines().collect();
        // A table cannot be printed as a scalar. Propagate possible table
        // arguments through calls before selecting parameters for snapshots.
        let (scalar_parameters, table_parameters) = parameter_shapes(&lines);
        let (freed, tables) = snapshot_exclusions(&lines);
        let dynamic = dynamic_tables(&lines, source);
        let initialized = super::debug_flow::initialized_before(&lines);
        let (main_ordered, unordered_procedures) = ordered_scopes(&lines);
        let mut main = Scope::default();
        main.preamble = main_ordered;
        let mut procedure: Option<Scope> = None;
        let mut scopes = vec![Vec::new(); lines.len() + 1];
        let mut result = String::new();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = numbered(line);
            if trimmed.is_empty() || trimmed.starts_with('*') {
                result.push_str(line);
                result.push('\n');
                continue;
            }
            let (label, body) = trimmed
                .split_once(char::is_whitespace)
                .ok_or_else(|| unsupported(index + 1))?;
            if label.parse::<i64>().is_err() {
                return Err(unsupported(index + 1));
            }
            let body = body.trim();
            let upper = body.to_ascii_uppercase();
            if body.starts_with('*') {
                result.push_str(line);
                result.push('\n');
                continue;
            }
            if upper.starts_with("PROCEDURE ") {
                if procedure.is_some() {
                    return Err(unsupported(index + 1));
                }
                let (Some(open), Some(close)) = (body.find('('), body.find(')')) else {
                    return Err(unsupported(index + 1));
                };
                if open >= close {
                    return Err(unsupported(index + 1));
                }
                let mut scope = Scope::default();
                scope.preamble = !unordered_procedures.contains(&(index + 1));
                let name = body[10..open]
                    .trim()
                    .trim_start_matches('&')
                    .to_ascii_lowercase();
                for parameter in body[open + 1..close].split(',').map(str::trim) {
                    let parameter = parameter.trim_start_matches('&').trim();
                    if !parameter.is_empty() {
                        if !identifier(parameter) {
                            return Err(unsupported(index + 1));
                        }
                        if scalar_parameters.get(&name).is_some_and(|names| {
                            names.iter().any(|n| n.eq_ignore_ascii_case(parameter))
                        }) || dynamic
                            .helpers
                            .contains_key(&parameter.to_ascii_lowercase())
                        {
                            scope.add(parameter);
                        }
                        if let Some(elements) =
                            table_parameters.get(&(name.clone(), parameter.to_ascii_lowercase()))
                        {
                            for element in elements {
                                scope.add(element);
                            }
                        }
                    }
                }
                procedure = Some(scope);
                if let Some(helpers) = dynamic.locals.get(&(index + 1)) {
                    result.push_str(label);
                    result.push(' ');
                    result.push_str(body);
                    if upper.contains(" LOCAL ") {
                        result.push_str(", ");
                    } else {
                        result.push_str(" LOCAL ");
                    }
                    result.push_str(&helpers.join(", "));
                } else {
                    result.push_str(line);
                }
                result.push('\n');
                continue;
            }
            if upper == "RETOUR" && procedure.is_some() {
                procedure = None;
                result.push_str(line);
                result.push('\n');
                continue;
            }
            let scope = procedure.as_mut().unwrap_or(&mut main);
            let mut candidates = scope.names.clone();
            for name in &initialized[index] {
                if !candidates
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(name))
                {
                    candidates.push(name.clone());
                }
            }
            let names: Vec<String> = candidates
                .iter()
                .filter(|name| {
                    let (root, indexed) = name
                        .split_once('[')
                        .map_or((name.as_str(), false), |(root, _)| (root, true));
                    let root = root.to_ascii_lowercase();
                    !freed.contains(&root)
                        && !(indexed
                            && dynamic.helpers.contains_key(&root)
                            && !dynamic.indexed_helpers.contains_key(&compact_name(name)))
                        && (indexed
                            || !tables.contains(&root)
                            || dynamic.helpers.contains_key(&root))
                })
                .cloned()
                .collect();
            scopes[index + 1] = names.clone();
            result.push_str(label);
            let trace_start = result.len();
            result.push_str(&format!(" AFFICHER '{prefix}B{}:1';", index + 1));
            for (number, name) in names.iter().enumerate() {
                if let Some(helper) = dynamic.indexed_helpers.get(&compact_name(name)) {
                    let root = name
                        .split_once('[')
                        .map_or("", |(root, _)| root.trim())
                        .to_ascii_lowercase();
                    let table_guard = dynamic
                        .helpers
                        .get(&root)
                        .map_or(String::new(), |flag| format!(" ET {flag} = 0"));
                    result.push_str(&format!(
                        " SI {helper} = 1{table_guard} ALORS DEBUT AFFICHER '{prefix}V{number}'; AFFICHER {name}; FIN;"
                    ));
                } else if let Some(helper) = dynamic.helpers.get(&name.to_ascii_lowercase()) {
                    result.push_str(&format!(
                        " SI {helper} = 1 ALORS DEBUT AFFICHER '{prefix}T{number}'; GARER {name}, {number}, '{prefix}'; FIN;"
                    ));
                } else {
                    result.push_str(&format!(" AFFICHER '{prefix}V{number}'; AFFICHER {name};"));
                }
            }
            result.push_str(&format!(" AFFICHER '{prefix}S';"));
            // Straight-line statements can be stepped separately without
            // changing the meaning of conditional or compound statements.
            let parts = super::views::straight_line_statements(body);
            if parts.len() > 1 {
                let trace = result[trace_start..].to_owned();
                let body_offset = line.find(body).unwrap_or(0);
                for (part_index, (offset, statement)) in parts.iter().enumerate() {
                    if part_index > 0 {
                        let column = line[..body_offset + offset].chars().count() + 1;
                        let marker = format!("{prefix}B{}:1", index + 1);
                        let replacement = format!("{prefix}B{}:{column}", index + 1);
                        result.push(';');
                        result.push_str(&trace.replace(&marker, &replacement));
                    }
                    result.push(' ');
                    result.push_str(statement);
                }
            } else {
                result.push(' ');
                result.push_str(body);
            }
            if let Some(guards) = dynamic.guards.get(&(index + 1)) {
                for (helper, dimensions) in guards {
                    result.push_str(&format!(
                        "; {helper} <- 0; SI {} <= 128 ALORS {helper} <- 1",
                        dimensions
                            .iter()
                            .map(|dimension| format!("({dimension})"))
                            .collect::<Vec<_>>()
                            .join(" * ")
                    ));
                }
            }
            if let Some(guards) = dynamic.indexed_guards.get(&(index + 1)) {
                for (helper, bounds) in guards {
                    let condition = bounds
                        .iter()
                        .map(|(dimension, index)| format!("({dimension}) >= {index}"))
                        .collect::<Vec<_>>()
                        .join(" ET ");
                    result.push_str(&format!(
                        "; {helper} <- 0; SI {condition} ALORS {helper} <- 1"
                    ));
                }
            }
            result.push('\n');
            // Only add values after an unconditional straight-line initialization.
            // Once control flow appears, later assignments may be bypassed.
            if scope.preamble && !body.contains(';') {
                if let Some(name) = assignment_target(body) {
                    if identifier(name.trim()) {
                        scope.add(name.trim());
                    } else {
                        scope.preamble = false;
                    }
                } else if upper.starts_with("LIRE ") {
                    let names: Vec<&str> = body[5..].split(',').map(str::trim).collect();
                    if names.iter().all(|name| identifier(name)) {
                        for name in names {
                            scope.add(name);
                        }
                    } else {
                        scope.preamble = false;
                    }
                } else if upper.starts_with("TABLEAU ") {
                    if let Some(elements) = table_elements(body) {
                        for element in elements {
                            scope.add(&element);
                        }
                    } else {
                        scope.preamble = false;
                    }
                } else {
                    scope.preamble = false;
                }
            } else {
                scope.preamble = false;
            }
            if scope.names.len() > 128 || result.len() > 4 * 1024 * 1024 {
                return Err("O programa excede o limite da depuração LSE.".to_owned());
            }
        }
        Ok((
            result,
            Self {
                source: None,
                prefix,
                scopes,
                location: None,
                values: Vec::new(),
                pending: None,
                pending_store: None,
                dynamic_tables: dynamic.helpers.into_keys().collect(),
                skip_newline: false,
            },
        ))
    }

    pub(super) fn with_source(mut self, path: PathBuf, source: Arc<str>) -> Self {
        self.source = Some((path, source));
        self
    }

    pub(super) fn matches_prefix(&self, text: &str) -> bool {
        self.pending.is_some() || text.starts_with(&self.prefix)
    }

    pub(super) fn output(&mut self, text: &str, io: &mut WorkerIo) -> Result<bool, String> {
        if let Some(index) = self.pending.take() {
            let name = self.scopes[self.location.ok_or("trace inválido")?.0][index].clone();
            self.record_value(name, text.to_owned());
            self.skip_newline = true;
            return Ok(true);
        }
        let Some(frame) = text.strip_prefix(&self.prefix) else {
            return Ok(false);
        };
        self.skip_newline = true;
        if let Some(location) = frame.strip_prefix('B') {
            let (line, column) = location.split_once(':').ok_or("trace inválido")?;
            self.location = Some((
                line.parse().map_err(|_| "trace inválido")?,
                column.parse().map_err(|_| "trace inválido")?,
            ));
            self.values.clear();
        } else if let Some(index) = frame.strip_prefix('T') {
            let index: usize = index.parse().map_err(|_| "trace inválido")?;
            if self
                .location
                .and_then(|(line, _)| self.scopes.get(line))
                .and_then(|scope| scope.get(index))
                .is_none_or(|name| !self.dynamic_tables.contains(&name.to_ascii_lowercase()))
            {
                return Err("trace inválido".to_owned());
            }
            self.pending_store = Some(index);
        } else if let Some(index) = frame.strip_prefix('V') {
            let index: usize = index.parse().map_err(|_| "trace inválido")?;
            if self
                .location
                .and_then(|(line, _)| self.scopes.get(line))
                .and_then(|scope| scope.get(index))
                .is_none()
            {
                return Err("trace inválido".to_owned());
            }
            self.pending = Some(index);
        } else if frame == "S" {
            let (line, column) = self.location.take().ok_or("trace inválido")?;
            if io.poll_stop() {
                io.stopped = true;
                return Err(STOP_SENTINEL.to_owned());
            }
            if io.debugging {
                let mut snapshot = WorkerIo::execution_snapshot(
                    line,
                    column,
                    std::mem::take(&mut self.values),
                    Some(DebugPauseReason::Step),
                );
                if let Some((path, source)) = &self.source {
                    snapshot = snapshot.with_source(path.clone(), Arc::clone(source));
                }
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

    pub(super) fn store(
        &mut self,
        file: &str,
        key: f64,
        value: &StoredValue,
    ) -> Result<bool, String> {
        if file != self.prefix || self.pending_store.is_none() {
            return Ok(false);
        }
        let index = key as usize;
        if !key.is_finite()
            || key < 0.0
            || key != index as f64
            || self.pending_store.take() != Some(index)
        {
            return Err("trace inválido".to_owned());
        }
        let name = self
            .location
            .filter(|_| key.is_finite() && key >= 0.0 && key == index as f64)
            .and_then(|(line, _)| self.scopes.get(line))
            .and_then(|scope| scope.get(index))
            .filter(|name| self.dynamic_tables.contains(&name.to_ascii_lowercase()))
            .cloned()
            .ok_or("trace inválido")?;
        let StoredValue::Array {
            dimensions,
            elements,
            ..
        } = value
        else {
            return Err("trace inválido".to_owned());
        };
        let count = dimensions
            .iter()
            .try_fold(1usize, |n, d| n.checked_mul(*d))
            .ok_or("trace inválido")?;
        if dimensions.is_empty()
            || dimensions.contains(&0)
            || count != elements.len()
            || count > 128
        {
            return Err("trace inválido".to_owned());
        }
        for (mut offset, value) in elements.iter().enumerate() {
            if self.values.len() >= 128 {
                break;
            }
            let mut indices = vec![0; dimensions.len()];
            for (index, dimension) in indices.iter_mut().zip(dimensions).rev() {
                *index = offset % dimension + 1;
                offset /= dimension;
            }
            let value = match value {
                StoredScalar::Real(number) => number.to_string(),
                StoredScalar::Text(text) => text.clone(),
                StoredScalar::Boolean(value) => if *value { "VRAI" } else { "FAUX" }.to_owned(),
            };
            self.record_value(
                format!(
                    "{name}[{}]",
                    indices
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(",")
                ),
                value,
            );
        }
        Ok(true)
    }
}

// LIBERER can remove a variable through a reference parameter. Exclude
// potentially affected values from snapshots throughout the program.
fn snapshot_exclusions(
    lines: &[&str],
) -> (
    std::collections::HashSet<String>,
    std::collections::HashSet<String>,
) {
    use std::collections::{HashMap, HashSet};
    let mut freed = HashSet::new();
    let mut table_counts = HashMap::<String, usize>::new();
    let mut calls = Vec::new();
    let mut has_free = false;
    let mut in_procedure = false;
    let mut replaces_table = false;
    for line in lines {
        let body = numbered(line)
            .split_once(char::is_whitespace)
            .map_or("", |(_, body)| body);
        let upper = body.to_ascii_uppercase();
        if upper.trim_start().starts_with("PROCEDURE ") {
            in_procedure = true;
        } else if upper.trim() == "RETOUR" {
            in_procedure = false;
        }
        for part in upper.split(|c: char| c == ';' || c == '\'').map(str::trim) {
            if let Some((_, tail)) = part.split_once("LIBERER ") {
                has_free = true;
                let tail = tail.split(" SINON ").next().unwrap_or(tail);
                for name in tail
                    .split(',')
                    .map(str::trim)
                    .filter(|name| identifier(name))
                {
                    freed.insert(name.to_ascii_lowercase());
                }
            }
            if let Some(rest) = part.strip_prefix("TABLEAU ") {
                replaces_table |= in_procedure;
                let graphic = rest.trim_start().starts_with("FORME ");
                for declaration in rest.split(',') {
                    if let Some((name, _)) = declaration.split_once('[')
                        && let Some(name) = name.split_whitespace().last()
                    {
                        *table_counts.entry(name.to_ascii_lowercase()).or_default() += 1;
                        if graphic {
                            freed.insert(name.to_ascii_lowercase());
                        }
                    }
                }
            }
            if let Some((_, rest)) = part.split_once("CHARGER ")
                && let Some(name) = rest.split(',').next().map(str::trim)
                && identifier(name)
            {
                has_free = true;
                freed.insert(name.to_ascii_lowercase());
            }
        }
        calls.extend(procedure_calls(line));
    }
    if has_free {
        // A call may free a by-reference argument through an arbitrary chain.
        for (_, args) in &calls {
            for arg in args {
                if identifier(arg) {
                    freed.insert(arg.clone());
                }
            }
        }
    }
    if replaces_table {
        // A declaration in a procedure can replace a table passed by reference
        // with a different shape. Do not inspect any potentially affected alias.
        for (_, args) in &calls {
            for arg in args {
                if identifier(arg) {
                    freed.insert(arg.clone());
                }
            }
        }
    }
    for (name, count) in &table_counts {
        if *count > 1 {
            freed.insert(name.clone());
        }
    }
    (freed, table_counts.into_keys().collect())
}

pub(super) fn numbered(line: &str) -> &str {
    let line = line.trim();
    line.strip_prefix('?').map(str::trim_start).unwrap_or(line)
}

// Labels execute in numeric order, even when their physical order differs.
// In that case do not infer initialization from the source order.
fn ordered_scopes(lines: &[&str]) -> (bool, std::collections::HashSet<usize>) {
    use std::collections::HashSet;
    let mut last = None;
    let mut procedure = None;
    let mut main_last = None;
    let mut main_ordered = true;
    let mut unordered = HashSet::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((label, body)) = numbered(line).split_once(char::is_whitespace) else {
            continue;
        };
        let Ok(label) = label.parse::<i64>() else {
            continue;
        };
        let upper = body.trim().to_ascii_uppercase();
        if upper.starts_with("PROCEDURE ") {
            procedure = Some(index + 1);
            last = None;
            continue;
        }
        if upper == "RETOUR" && procedure.is_some() {
            procedure = None;
            last = None;
            continue;
        }
        if let Some(id) = procedure {
            if last.is_some_and(|previous| label <= previous) {
                unordered.insert(id);
            }
            last = Some(label);
        } else {
            if main_last.is_some_and(|previous| label <= previous) {
                main_ordered = false;
            }
            main_last = Some(label);
        }
    }
    (main_ordered, unordered)
}

// Conservatively exclude parameters that can refer to a whole table.
// Indexed arguments are scalar. Follow parameter aliases through recursive calls.
fn parameter_shapes(
    lines: &[&str],
) -> (
    std::collections::HashMap<String, Vec<String>>,
    std::collections::HashMap<(String, String), Vec<String>>,
) {
    use std::collections::{HashMap, HashSet};
    let mut signatures = HashMap::<String, Vec<String>>::new();
    let mut tables = HashSet::<String>::new();
    let mut table_shapes = HashMap::<String, Vec<String>>::new();
    let mut local_names = HashSet::<String>::new();
    let mut in_procedure = false;
    let mut main_preamble = ordered_scopes(lines).0;
    for line in lines {
        let Some((_, body)) = numbered(line).split_once(char::is_whitespace) else {
            continue;
        };
        let body = body.trim();
        let upper = body.to_ascii_uppercase();
        // Declarations may also occur after a semicolon on the same line.
        // Treat any such name as a possible table, even when its shape is unknown.
        for part in upper.split(';').map(str::trim) {
            if let Some(rest) = part.strip_prefix("TABLEAU ") {
                for declaration in rest.split(',') {
                    if let Some((name, _)) = declaration.split_once('[')
                        && let Some(name) = name.split_whitespace().last()
                    {
                        tables.insert(name.to_ascii_lowercase());
                    }
                }
            }
        }
        if upper.starts_with("PROCEDURE ") {
            in_procedure = true;
            if let Some((_, locals)) = upper.split_once(" LOCAL ") {
                local_names.extend(locals.split(',').map(|n| n.trim().to_ascii_lowercase()));
            }
            if let (Some(open), Some(close)) = (body.find('('), body.find(')')) {
                let name = body[10..open]
                    .trim()
                    .trim_start_matches('&')
                    .to_ascii_lowercase();
                let params = body[open + 1..close]
                    .split(',')
                    .map(|p| p.trim().trim_start_matches('&').to_ascii_lowercase())
                    .filter(|p| !p.is_empty())
                    .collect();
                signatures.insert(name, params);
            }
        } else if upper == "RETOUR" && in_procedure {
            in_procedure = false;
        } else if upper.starts_with("TABLEAU ") {
            if !in_procedure
                && main_preamble
                && let Some(elements) = table_elements(body)
            {
                for element in elements {
                    if let Some((name, indices)) = element.split_once('[') {
                        table_shapes
                            .entry(name.to_ascii_lowercase())
                            .or_default()
                            .push(format!("[{indices}"));
                    }
                }
            }
            let rest = body[8..].trim();
            for part in rest.split(',') {
                if let Some((name, _)) = part.split_once('[') {
                    if let Some(name) = name.split_whitespace().last() {
                        tables.insert(name.to_ascii_lowercase());
                    }
                }
            }
        } else if !in_procedure && !upper.starts_with("CHAINE ") && !upper.starts_with("BOOLEEN ") {
            main_preamble = false;
        }
    }
    let mut calls = Vec::<(String, Vec<String>)>::new();
    let mut dynamic = false;
    for line in lines {
        let Some((_, body)) = numbered(line).split_once(char::is_whitespace) else {
            continue;
        };
        if body
            .trim_start()
            .to_ascii_uppercase()
            .starts_with("PROCEDURE ")
        {
            continue;
        }
        for (name, args) in procedure_calls(body) {
            if signatures.contains_key(&name) {
                calls.push((name, args));
            } else {
                dynamic = true;
            }
        }
    }
    // Capture table parameters only when every visible call passes a
    // directly declared table with the same constant shape. Avoid ambiguous
    // names that can also denote parameters in another frame.
    let mut table_parameters = HashMap::new();
    if !dynamic {
        let mut parameter_names: HashSet<String> = signatures.values().flatten().cloned().collect();
        parameter_names.extend(local_names);
        for (name, params) in &signatures {
            let matching: Vec<_> = calls.iter().filter(|(called, _)| called == name).collect();
            if matching.is_empty() {
                continue;
            }
            for (index, parameter) in params.iter().enumerate() {
                let mut shape: Option<&Vec<String>> = None;
                let mut valid = true;
                for (_, args) in &matching {
                    let Some(arg) = args.get(index) else {
                        valid = false;
                        break;
                    };
                    if parameter_names.contains(arg) {
                        valid = false;
                        break;
                    }
                    let Some(candidate) = table_shapes.get(arg) else {
                        valid = false;
                        break;
                    };
                    if shape.is_some_and(|previous| previous != candidate) {
                        valid = false;
                        break;
                    }
                    shape = Some(candidate);
                }
                if valid && let Some(shape) = shape {
                    table_parameters.insert(
                        (name.clone(), parameter.clone()),
                        shape
                            .iter()
                            .map(|suffix| format!("{parameter}{suffix}"))
                            .collect(),
                    );
                }
            }
        }
    }
    let mut unsafe_names = tables;
    if dynamic {
        for params in signatures.values() {
            unsafe_names.extend(params.iter().cloned());
        }
    }
    loop {
        let old = unsafe_names.len();
        for (name, args) in &calls {
            if let Some(params) = signatures.get(name) {
                for (param, arg) in params.iter().zip(args) {
                    if unsafe_names.contains(arg) {
                        unsafe_names.insert(param.clone());
                    }
                }
            }
        }
        if unsafe_names.len() == old {
            break;
        }
    }
    for (name, params) in &mut signatures {
        if !calls.iter().any(|(called, _)| called == name) {
            params.clear();
        } else {
            params.retain(|p| !unsafe_names.contains(p));
        }
    }
    (signatures, table_parameters)
}

fn procedure_calls(body: &str) -> Vec<(String, Vec<String>)> {
    let bytes = body.as_bytes();
    let mut calls = Vec::new();
    let mut i = 0;
    let mut quoted = false;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            if quoted && bytes.get(i + 1) == Some(&b'\'') {
                i += 2;
                continue;
            }
            quoted = !quoted;
        } else if !quoted && bytes[i] == b'&' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
                end += 1;
            }
            if end > start && bytes.get(end) == Some(&b'(') {
                let mut depth = 1;
                let mut arg_start = end + 1;
                let mut args = Vec::new();
                let mut j = arg_start;
                while j < bytes.len() && depth > 0 {
                    match bytes[j] {
                        b'(' | b'[' => depth += 1,
                        b')' | b']' => {
                            depth -= 1;
                            if depth == 0 {
                                args.push(body[arg_start..j].trim().to_ascii_lowercase());
                            }
                        }
                        b',' if depth == 1 => {
                            args.push(body[arg_start..j].trim().to_ascii_lowercase());
                            arg_start = j + 1;
                        }
                        _ => (),
                    }
                    j += 1;
                }
                if depth == 0 {
                    calls.push((body[start..end].to_ascii_lowercase(), args));
                }
            }
        }
        i += 1;
    }
    calls
}

struct Scope {
    names: Vec<String>,
    preamble: bool,
}

#[derive(Default)]
struct DynamicTables {
    helpers: std::collections::HashMap<String, String>,
    guards: std::collections::HashMap<usize, Vec<(String, Vec<String>)>>,
    indexed_helpers: std::collections::HashMap<String, String>,
    indexed_guards: std::collections::HashMap<usize, Vec<(String, Vec<(String, usize)>)>>,
    locals: std::collections::HashMap<usize, Vec<String>>,
}

fn compact_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

// Only simple, side-effect-free dimensions can be checked after allocation.
// A private flag prevents the interpreter's record conversion from copying
// large arrays. Procedure flags are local to each recursive call.
fn dynamic_tables(lines: &[&str], source: &str) -> DynamicTables {
    use std::collections::{BTreeSet, HashMap, HashSet};
    let mut result = DynamicTables::default();
    let lower = source.to_ascii_lowercase();
    let procedures: HashSet<String> = lines
        .iter()
        .filter_map(|line| {
            let (_, body) = numbered(line).split_once(char::is_whitespace)?;
            let body = body.trim();
            if !body.get(..10)?.eq_ignore_ascii_case("PROCEDURE ") {
                return None;
            }
            Some(
                body[10..]
                    .split_once('(')?
                    .0
                    .trim()
                    .trim_start_matches('&')
                    .to_ascii_lowercase(),
            )
        })
        .collect();
    if lines.iter().any(|line| {
        procedure_calls(line)
            .iter()
            .any(|(name, _)| !procedures.contains(name))
    }) {
        return result;
    }
    // Literal indexed assignments establish the value's existence through
    // control flow. Guard each such element against the allocated dimensions,
    // even when the complete table is too large to copy.
    let mut indices = HashMap::<String, BTreeSet<Vec<usize>>>::new();
    let mut declaration_counts = HashMap::<String, usize>::new();
    for line in lines {
        let Some((_, body)) = numbered(line).split_once(char::is_whitespace) else {
            continue;
        };
        if body
            .trim_start()
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("TABLEAU "))
            && let Some(declarations) = simple_table_dimensions(body.trim())
        {
            for (name, _) in declarations {
                *declaration_counts
                    .entry(name.to_ascii_lowercase())
                    .or_default() += 1;
            }
        }
        let Some(target) = assignment_target(body.split(';').next().unwrap_or("")) else {
            continue;
        };
        let Some((root, rest)) = target.split_once('[') else {
            continue;
        };
        let Some(rest) = rest.strip_suffix(']') else {
            continue;
        };
        let Ok(values) = rest
            .split(',')
            .map(|n| n.trim().parse::<usize>())
            .collect::<Result<Vec<_>, _>>()
        else {
            continue;
        };
        if values.iter().any(|n| *n == 0) {
            continue;
        }
        let entries = indices.entry(root.trim().to_ascii_lowercase()).or_default();
        if entries.len() < 128 {
            entries.insert(values);
        }
    }
    let mut procedure = None;
    let mut next_helper = 0;
    for (index, line) in lines.iter().enumerate() {
        let Some((_, body)) = numbered(line).split_once(char::is_whitespace) else {
            continue;
        };
        let body = body.trim();
        let upper = body.to_ascii_uppercase();
        if upper.starts_with("PROCEDURE ") {
            procedure = Some(index + 1);
            continue;
        }
        if upper == "RETOUR" {
            procedure = None;
            continue;
        }
        if !upper.starts_with("TABLEAU ") || body.contains(';') || table_elements(body).is_some() {
            continue;
        }
        let Some(declarations) = simple_table_dimensions(body) else {
            continue;
        };
        if declarations
            .iter()
            .any(|(name, _)| declaration_counts.get(&name.to_ascii_lowercase()) != Some(&1))
        {
            continue;
        }
        if declarations.iter().any(|(name, _)| {
            declarations.iter().any(|(_, dimensions)| {
                dimensions.iter().any(|dimension| {
                    dimension
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|token| token.eq_ignore_ascii_case(name))
                })
            })
        }) {
            // A declaration can replace a variable used by another dimension.
            continue;
        }
        for (name, dimensions) in declarations {
            let helper = loop {
                if next_helper >= 10_000 {
                    return result;
                }
                let candidate = format!("Z{next_helper:04}");
                next_helper += 1;
                if !lower.contains(&candidate.to_ascii_lowercase()) {
                    break candidate;
                }
            };
            result
                .helpers
                .insert(name.to_ascii_lowercase(), helper.clone());
            result
                .guards
                .entry(index + 1)
                .or_default()
                .push((helper.clone(), dimensions.clone()));
            if let Some(procedure) = procedure {
                result.locals.entry(procedure).or_default().push(helper);
            }
            if let Some(entries) = indices.get(&name.to_ascii_lowercase()) {
                for entry in entries
                    .iter()
                    .filter(|entry| entry.len() == dimensions.len())
                {
                    if result.indexed_helpers.len() >= 256 {
                        break;
                    }
                    let helper = loop {
                        if next_helper >= 10_000 {
                            return result;
                        }
                        let candidate = format!("Z{next_helper:04}");
                        next_helper += 1;
                        if !lower.contains(&candidate.to_ascii_lowercase()) {
                            break candidate;
                        }
                    };
                    let key = format!(
                        "{}[{}]",
                        name.to_ascii_lowercase(),
                        entry
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(",")
                    );
                    result.indexed_helpers.insert(key, helper.clone());
                    result.indexed_guards.entry(index + 1).or_default().push((
                        helper.clone(),
                        dimensions
                            .iter()
                            .cloned()
                            .zip(entry.iter().copied())
                            .collect(),
                    ));
                    if let Some(procedure) = procedure {
                        result.locals.entry(procedure).or_default().push(helper);
                    }
                }
            }
        }
    }
    attach_global_table_parameters(lines, &mut result);
    result
}

// A reference parameter can share the allocation guard of a global table
// that might be shadowed, freed, replaced or passed through another frame.
fn attach_global_table_parameters(lines: &[&str], tables: &mut DynamicTables) {
    use std::collections::{HashMap, HashSet};
    if tables.helpers.is_empty() {
        return;
    }
    let mut owner = None;
    let mut owners = vec![None; lines.len()];
    let mut signatures = HashMap::<String, (usize, Vec<String>)>::new();
    let mut global_tables = HashSet::new();
    let mut declarations = HashMap::<String, usize>::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((_, body)) = numbered(line).split_once(char::is_whitespace) else {
            continue;
        };
        let body = body.trim();
        let upper = body.to_ascii_uppercase();
        if upper.starts_with("PROCEDURE ") {
            let (Some(open), Some(close)) = (body.find('('), body.find(')')) else {
                return;
            };
            if open >= close {
                return;
            }
            let name = body[10..open]
                .trim()
                .trim_start_matches('&')
                .to_ascii_lowercase();
            let params = body[open + 1..close]
                .split(',')
                .map(|p| p.trim().trim_start_matches('&').to_ascii_lowercase())
                .collect();
            signatures.insert(name, (index, params));
            owner = Some(index);
        }
        owners[index] = owner;
        if upper.split(';').any(|part| {
            let part = part.trim_start();
            part.starts_with("LIBERER ") || part.starts_with("CHARGER ")
        }) || upper.contains(" LIBERER ")
            || upper.contains(" CHARGER ")
            || upper.contains(" TABLEAU ")
        {
            return;
        }
        for part in upper.split(';').map(str::trim) {
            if part.starts_with("TABLEAU ") {
                if owner.is_some() {
                    return;
                }
                if let Some(decls) = simple_table_dimensions(part) {
                    for (name, _) in decls {
                        *declarations.entry(name.to_ascii_lowercase()).or_default() += 1;
                    }
                } else {
                    return;
                }
            }
        }
        if upper == "RETOUR" {
            owner = None;
        }
    }
    for name in tables.helpers.keys() {
        if declarations.get(name) == Some(&1) {
            global_tables.insert(name.clone());
        }
    }
    let initialized = super::debug_flow::initialized_before(lines);
    let mut calls = HashMap::<String, Vec<(usize, Vec<String>)>>::new();
    for (index, line) in lines.iter().enumerate() {
        if let Some((_, body)) = numbered(line).split_once(char::is_whitespace)
            && !body
                .trim_start()
                .to_ascii_uppercase()
                .starts_with("PROCEDURE ")
        {
            for (name, args) in procedure_calls(body) {
                calls.entry(name).or_default().push((index, args));
            }
        }
    }
    for (routine, (routine_index, params)) in &signatures {
        let Some(calls) = calls.get(routine) else {
            continue;
        };
        for (position, param) in params.iter().enumerate() {
            if !identifier(param)
                || tables.helpers.contains_key(param)
                || signatures
                    .values()
                    .filter(|(_, p)| p.contains(param))
                    .count()
                    != 1
            {
                continue;
            }
            // The helper map is keyed by name. Avoid applying an alias to a
            // different variable with the same spelling in another scope.
            if lines.iter().enumerate().any(|(i, line)| {
                owners[i] != Some(*routine_index)
                    && line
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|word| word.eq_ignore_ascii_case(param))
            }) {
                continue;
            }
            let Some(actual) = calls.first().and_then(|(_, args)| args.get(position)) else {
                continue;
            };
            if !global_tables.contains(actual)
                || actual == param
                || calls.iter().any(|(line, args)| {
                    owners[*line].is_some()
                        || args.get(position) != Some(actual)
                        || !initialized[*line]
                            .iter()
                            .any(|n| n.eq_ignore_ascii_case(actual))
                })
            {
                continue;
            }
            let helper = tables.helpers[actual].clone();
            tables.helpers.insert(param.clone(), helper);
        }
    }
}

pub(super) fn simple_table_dimensions(body: &str) -> Option<Vec<(String, Vec<String>)>> {
    let mut rest = body.get(8..)?.trim();
    for kind in ["CHAINE ", "BOOLEEN ", "FORME "] {
        if rest
            .get(..kind.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(kind))
        {
            rest = rest[kind.len()..].trim_start();
            break;
        }
    }
    let mut declarations = Vec::new();
    while !rest.is_empty() {
        let (name, dimensions) = rest.split_once('[')?;
        let name = name.trim();
        if !identifier(name) {
            return None;
        }
        let (dimensions, tail) = dimensions.split_once(']')?;
        let dimensions: Vec<String> = dimensions
            .split(',')
            .map(str::trim)
            .map(str::to_owned)
            .collect();
        if dimensions.is_empty()
            || dimensions.len() > 7
            || dimensions
                .iter()
                .any(|dimension| !pure_dimension(dimension))
        {
            return None;
        }
        declarations.push((name.to_owned(), dimensions));
        rest = tail.trim();
        if !rest.is_empty() {
            rest = rest.strip_prefix(',')?.trim_start();
        }
    }
    Some(declarations)
}

// Arithmetic on variables and numeric literals has no host effects. Calls,
// indexing and procedure references are deliberately excluded.
fn pure_dimension(dimension: &str) -> bool {
    if dimension.is_empty() || dimension.len() > 128 {
        return false;
    }
    let bytes = dimension.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphabetic() {
            let start = index;
            while index < bytes.len() && bytes[index].is_ascii_alphanumeric() {
                index += 1;
            }
            if !identifier(&dimension[start..index])
                || bytes[index..]
                    .iter()
                    .find(|byte| !byte.is_ascii_whitespace())
                    == Some(&b'(')
            {
                return false;
            }
        } else if byte.is_ascii_digit() || b"+-*/(). ".contains(&byte) || byte.is_ascii_whitespace()
        {
            index += 1;
        } else {
            return false;
        }
    }
    true
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            names: Vec::new(),
            preamble: true,
        }
    }
}

impl Scope {
    fn add(&mut self, name: &str) {
        if !self.names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            self.names.push(name.to_owned());
        }
    }
}

fn table_elements(body: &str) -> Option<Vec<String>> {
    let rest = body.get(8..)?.trim();
    let rest = ["CHAINE ", "BOOLEEN ", "FORME "]
        .iter()
        .find_map(|kind| {
            rest.get(..kind.len())
                .filter(|s| s.eq_ignore_ascii_case(kind))
                .map(|_| &rest[kind.len()..])
        })
        .unwrap_or(rest);
    // Restrict to constant dimensions so trace expressions cannot repeat
    // calls or evaluate a dimension differently from the original program.
    let mut elements = Vec::new();
    for declaration in rest.split("],") {
        let declaration = declaration.trim().trim_end_matches(']').trim();
        let (name, dimensions) = declaration.split_once('[')?;
        let name = name.trim();
        if !identifier(name) {
            return None;
        }
        let dimensions: Vec<usize> = dimensions
            .split(',')
            .map(|d| d.trim().parse::<usize>())
            .collect::<Result<_, _>>()
            .ok()?;
        if dimensions.is_empty() || dimensions.iter().any(|d| *d == 0) {
            return None;
        }
        let count = dimensions
            .iter()
            .try_fold(1usize, |n, d| n.checked_mul(*d))?;
        if count > 128 || elements.len() + count > 128 {
            return None;
        }
        for mut index in 0..count {
            let mut indices = vec![0; dimensions.len()];
            for (slot, dimension) in indices.iter_mut().zip(&dimensions).rev() {
                *slot = index % dimension + 1;
                index /= dimension;
            }
            elements.push(format!(
                "{name}[{}]",
                indices
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
    }
    Some(elements)
}

// LSE also accepts the historical underscore and equals assignment forms.
// Ignore operators in indices and quoted text.
pub(super) fn assignment_target(body: &str) -> Option<&str> {
    let mut depth = 0usize;
    let mut quoted = false;
    let mut chars = body.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if ch == '\'' {
            if quoted && chars.peek().is_some_and(|(_, next)| *next == '\'') {
                chars.next();
                continue;
            }
            quoted = !quoted;
        } else if !quoted {
            if depth == 0
                && (ch == '←' || ch == '_' || ch == '=' || body[index..].starts_with("<-"))
            {
                let target = body[..index].trim();
                return snapshot_target(target).then_some(target);
            }
            match ch {
                '[' | '(' => depth += 1,
                ']' | ')' => depth = depth.saturating_sub(1),
                _ => (),
            }
        }
    }
    None
}

pub(super) fn snapshot_target(name: &str) -> bool {
    if identifier(name) {
        return true;
    }
    let Some((root, indices)) = name.split_once('[') else {
        return false;
    };
    identifier(root.trim())
        && indices.strip_suffix(']').is_some_and(|indices| {
            !indices.is_empty()
                && indices
                    .split(',')
                    .all(|index| index.trim().parse::<usize>().is_ok_and(|n| n > 0))
        })
}

pub(super) fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 5
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric())
}

fn unsupported(line: usize) -> String {
    format!(
        "Depuração LSE indisponível nesta construção (linha {line}). Use Executar para o programa completo."
    )
}
