use std::path::PathBuf;
use std::sync::Arc;

use crate::features::execution::{ControlAction, DebugPauseReason, STOP_SENTINEL, WorkerIo};

#[derive(Clone)]
pub(super) struct Trace {
    source: Option<(PathBuf, Arc<str>)>,
    prefix: String,
    scopes: Arc<Vec<Vec<String>>>,
    location: Option<(usize, usize)>,
    values: Vec<(String, String)>,
    pending: Option<usize>,
    pub(super) visible_outputs: usize,
}

impl Trace {
    pub(super) fn instrument(source: &str) -> Result<(String, Self), String> {
        if source.len() > 256 * 1024 {
            return Err("O programa excede o limite da depuração AlgoBox.".to_owned());
        }
        let prefix = (0..1024)
            .map(|n| format!("__potoo_algo_trace_{n}_"))
            .find(|prefix| !source.contains(prefix))
            .ok_or("Não foi possível preparar a depuração AlgoBox.")?;
        let lines: Vec<&str> = source.lines().collect();
        let mut globals = Vec::new();
        let mut functions = Vec::<Vec<String>>::new();
        let mut function_at = vec![None; lines.len()];
        let mut current = None;
        for (index, line) in lines.iter().enumerate() {
            let body = source_body(line);
            let upper = body.to_ascii_uppercase();
            if upper.starts_with("FONCTION ") {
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
                for name in body[open + 1..close]
                    .split(',')
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                {
                    if !identifier(name) {
                        return Err(unsupported(index + 1));
                    }
                    add_name(&mut names, name);
                }
                current = Some(functions.len());
                functions.push(names);
            }
            function_at[index] = current;
            if let Some(name) = declared_name(body) {
                if let Some(function) = current {
                    add_name(&mut functions[function], name);
                } else {
                    add_name(&mut globals, name);
                }
            }
            if upper == "FIN_FONCTION" {
                current = None;
            }
        }
        let mut scopes = vec![Vec::new(); lines.len() + 1];
        let mut in_body = false;
        let mut result = String::new();
        for (index, line) in lines.iter().enumerate() {
            let body = source_body(line);
            let upper = body.to_ascii_uppercase();
            let word = upper.split_whitespace().next().unwrap_or("");
            let column = line[..line.find(body).unwrap_or(0)].chars().count() + 1;
            if matches!(word, "DEBUT_ALGORITHME" | "DEBUT_FONCTION") {
                in_body = true;
            }
            if matches!(word, "FIN_ALGORITHME" | "FIN_FONCTION") {
                in_body = false;
            }
            let structural = body.is_empty()
                || body.starts_with("//")
                || !in_body
                || matches!(
                    word,
                    "FONCTION"
                        | "VARIABLES"
                        | "VARIABLES_FONCTION"
                        | "DEBUT_FONCTION"
                        | "DEBUT_ALGORITHME"
                        | "FIN_FONCTION"
                        | "FIN_ALGORITHME"
                        | "DEBUT_SI"
                        | "FIN_SI"
                        | "SINON"
                        | "DEBUT_SINON"
                        | "FIN_SINON"
                        | "DEBUT_POUR"
                        | "DEBUT_TANT_QUE"
                        | "FIN_POUR"
                        | "FIN_TANT_QUE"
                );
            if structural {
                result.push_str(line);
                result.push('\n');
                continue;
            }
            let supported = matches!(
                word,
                "SI" | "POUR"
                    | "TANT_QUE"
                    | "LIRE"
                    | "AFFICHER"
                    | "AFFICHER*"
                    | "AFFICHERCALCUL"
                    | "AFFICHERCALCUL*"
                    | "RENVOYER"
                    | "APPELER_FONCTION"
                    | "PAUSE"
                    | "EFFACER_GRAPHIQUE"
            ) || upper.starts_with("AFFICHER*")
                || upper.starts_with("AFFICHERCALCUL*")
                || word.starts_with("TRACER_POINT")
                || word.starts_with("TRACER_SEGMENT")
                || upper.contains(" PREND_LA_VALEUR ");
            if !supported {
                let command: String = word.chars().take(64).collect();
                return Err(format!(
                    "Depuração AlgoBox indisponível na linha {}: instrução sem transformação segura ({command}).",
                    index + 1
                ));
            }
            let mut names = function_at[index]
                .map(|f| functions[f].clone())
                .unwrap_or_default();
            for name in &globals {
                add_name(&mut names, name);
            }
            if names.len() > 128 {
                return Err(unsupported(index + 1));
            }
            scopes[index + 1] = names.clone();
            result.push_str(&format!("AFFICHER* \"{prefix}B{}:{column}\"\n", index + 1));
            for (number, name) in names.iter().enumerate() {
                result.push_str(&format!(
                    "AFFICHER* \"{prefix}V{number}\"\nAFFICHER* {name}\n"
                ));
            }
            result.push_str(&format!("AFFICHER* \"{prefix}S\"\n"));
            result.push_str(line);
            result.push('\n');
            if result.len() > 4 * 1024 * 1024 {
                return Err("O programa excede o limite da depuração AlgoBox.".to_owned());
            }
        }
        Ok((
            result,
            Self {
                source: None,
                prefix,
                scopes: Arc::new(scopes),
                location: None,
                values: Vec::new(),
                pending: None,
                visible_outputs: 0,
            },
        ))
    }

    pub(super) fn with_source(mut self, path: PathBuf, source: Arc<str>) -> Self {
        self.source = Some((path, source));
        self
    }

    pub(super) fn preparation_error(
        &self,
        generated: &str,
        diagnostic: &potoo_algobox_interpreter::Diagnostic,
    ) -> String {
        let marker = format!("AFFICHER* \"{}B", self.prefix);
        let line = generated
            .lines()
            .take(diagnostic.span.line)
            .filter_map(|line| line.strip_prefix(&marker))
            .filter_map(|location| location.split_once(':'))
            .filter_map(|(line, _)| line.parse::<usize>().ok())
            .last();
        match line {
            Some(line) => format!(
                "Não foi possível preparar a depuração AlgoBox próximo à linha {line}: {}",
                diagnostic.message
            ),
            None => format!(
                "Não foi possível preparar a depuração AlgoBox: {}",
                diagnostic.message
            ),
        }
    }

    pub(super) fn output(&mut self, text: &str, io: &mut WorkerIo) -> Result<bool, String> {
        if let Some(index) = self.pending.take() {
            self.values.push((
                self.scopes[self.location.ok_or("trace inválido")?.0][index].clone(),
                text.to_owned(),
            ));
            return Ok(true);
        }
        let Some(frame) = text.strip_prefix(&self.prefix) else {
            return Ok(false);
        };
        if let Some(location) = frame.strip_prefix('B') {
            let (line, column) = location.split_once(':').ok_or("trace inválido")?;
            self.location = Some((
                line.parse().map_err(|_| "trace inválido")?,
                column.parse().map_err(|_| "trace inválido")?,
            ));
            self.values.clear();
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
}

// The parser accepts optional numeric line labels and whole-line comments.
// Keep quoted text intact, including URLs containing "//".
pub(super) fn source_body(line: &str) -> &str {
    let line = line.trim();
    if let Some((label, body)) = line.split_once(": ")
        && !label.is_empty()
        && label.chars().all(|c| c.is_ascii_digit())
    {
        return body.trim();
    }
    line
}

fn add_name(names: &mut Vec<String>, name: &str) {
    if !names
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(name))
    {
        names.push(name.to_owned());
    }
}

fn declared_name(body: &str) -> Option<&str> {
    let position = body.to_ascii_uppercase().find(" EST_DU_TYPE ")?;
    let name = body[..position].trim();
    identifier(name).then_some(name)
}

fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
}

fn unsupported(line: usize) -> String {
    format!(
        "Depuração AlgoBox indisponível nesta construção (linha {line}). Use Executar para o programa completo."
    )
}
