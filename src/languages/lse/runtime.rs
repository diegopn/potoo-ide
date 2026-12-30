use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, HostRequest, HostValue, InputPrompt, STOP_SENTINEL,
    WorkerIo,
};
use potoo_lse_interpreter::{
    GraphicType, GraphicValue, GraphicsArgument, GraphicsResult, Host, Interpreter, StoredValue,
    SystemArgument, parse,
};

struct LseHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
    sources: HashMap<String, (PathBuf, Arc<str>)>,
    source: Arc<str>,
    names: HashMap<String, String>,
    last_debug_step: Option<(Option<PathBuf>, usize, usize, Vec<usize>)>,
    graphics: super::graphics::Graphics,
    graphics_started: bool,
}

impl LseHost<'_> {
    fn graphics_request(
        &mut self,
        function: &str,
        arguments: Vec<HostValue>,
    ) -> Result<(), String> {
        self.check_stop()?;
        self.io
            .request_host(HostRequest::Graphics {
                function: function.to_owned(),
                arguments,
            })
            .map(|_| ())
    }

    fn present_graphics(&mut self, frame: super::graphics::Frame) -> Result<(), String> {
        if !self.graphics_started {
            self.graphics_request("iniciar_modo_grafico", vec![HostValue::Logical(true)])?;
            self.graphics_request(
                "definir_titulo_janela",
                vec![HostValue::String("LSE".into())],
            )?;
            self.graphics_request(
                "definir_dimensoes_janela",
                vec![HostValue::Integer(640), HostValue::Integer(480)],
            )?;
            self.graphics_started = true;
        }
        self.graphics_request("definir_cor", vec![HostValue::Integer(0xFFFFFF)])?;
        self.graphics_request("limpar", vec![])?;
        let lines = frame
            .colored_pixel_lines(640.0, 480.0)
            .map(|(color, (x1, y1, x2, y2))| {
                HostValue::Array(vec![
                    HostValue::Real(x1),
                    HostValue::Real(y1),
                    HostValue::Real(x2),
                    HostValue::Real(y2),
                    HostValue::Integer(color),
                ])
            })
            .collect();
        self.graphics_request("desenhar_linhas", vec![HostValue::Array(lines)])?;
        self.graphics_request("renderizar", vec![])
    }

    fn check_stop(&mut self) -> Result<(), String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            Err(STOP_SENTINEL.to_owned())
        } else {
            Ok(())
        }
    }
}

impl Host for LseHost<'_> {
    fn should_stop(&mut self) -> bool {
        self.check_stop().is_err()
    }

    fn debug_enabled(&self) -> bool {
        self.io.debugging
    }

    fn debug_each_statement(&self) -> bool {
        true
    }

    fn debug_statement(
        &mut self,
        location: &potoo_lse_interpreter::DebugLocation,
        path: &[usize],
        values: &potoo_lse_interpreter::DebugSnapshot,
    ) -> potoo_lse_interpreter::DebugAction {
        use crate::features::execution::{ControlAction, DebugPauseReason};
        use potoo_lse_interpreter::{DebugAction, DebugSource};
        let source = match &location.source {
            DebugSource::Main => Some((None, Arc::clone(&self.source))),
            DebugSource::External(name) => self
                .sources
                .get(name)
                .map(|(path, text)| (Some(path.clone()), Arc::clone(text))),
        };
        let Some((source_path, text)) = source else {
            return DebugAction::Stop;
        };
        let column = location.source_column;
        // Only coalesce a first child when its parent paused at the same position.
        let duplicate = self
            .last_debug_step
            .as_ref()
            .is_some_and(|(source, line, col, parent)| {
                *source == source_path
                    && *line == location.source_line
                    && *col == column
                    && path.len() == parent.len() + 1
                    && path.starts_with(parent)
                    && path.last() == Some(&0)
            });
        self.last_debug_step = Some((
            source_path.clone(),
            location.source_line,
            column,
            path.to_vec(),
        ));
        if duplicate {
            return DebugAction::Continue;
        }
        const MAX_VARIABLES: usize = 128;
        const MAX_ARRAY_QUERY: usize = 64;
        let mut variables = Vec::new();
        for (name, value) in values.values() {
            let display_name = self.names.get(name).unwrap_or(name).clone();
            variables.push((display_name, debug_value(value)));
        }
        let mut remaining = MAX_VARIABLES.saturating_sub(variables.len());
        for (name, value) in values.values() {
            if remaining == 0 {
                break;
            }
            let potoo_lse_interpreter::DebugValue::Array { dimensions, .. } = value else {
                continue;
            };
            let indices = sample_indices(dimensions, remaining);
            // Procedure table parameters use the interpreter's canonical names.
            let display_name = if location.procedure.is_some() {
                name.as_str()
            } else {
                self.names.get(name).unwrap_or(name)
            };
            for chunk in indices.chunks(MAX_ARRAY_QUERY) {
                if let Ok(elements) = values.array_elements(name, chunk) {
                    for (index, value) in chunk.iter().zip(elements) {
                        let suffix = index
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(",");
                        variables.push((format!("{display_name}[{suffix}]"), debug_value(&value)));
                        remaining -= 1;
                    }
                }
            }
        }
        if values.omitted_variables && variables.len() < MAX_VARIABLES {
            variables.push(("…".into(), "…".into()));
        }
        let mut snapshot = WorkerIo::execution_snapshot(
            location.source_line,
            column,
            variables,
            Some(DebugPauseReason::Step),
        );
        if let Some(path) = source_path {
            snapshot = snapshot.with_source(path, text);
        }
        match self.io.await_action(snapshot) {
            Ok(ControlAction::Step) => DebugAction::Continue,
            Ok(ControlAction::Continue) => {
                self.io.debugging = false;
                DebugAction::Continue
            }
            _ => {
                self.io.stopped = true;
                DebugAction::Stop
            }
        }
    }

    fn input(&mut self) -> Result<String, String> {
        self.check_stop()?;
        let input = self.io.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: None,
            immediate_character: false,
        })?;
        Ok(input.trim_end_matches(['\r', '\n']).to_owned())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.check_stop()?;
        self.io.write_limited(text);
        Ok(())
    }

    fn newline(&mut self, count: usize) -> Result<(), String> {
        self.check_stop()?;
        let mut remaining = count;
        while remaining > 0 {
            let n = remaining.min(1024);
            self.io.write_limited(&"\n".repeat(n));
            remaining -= n;
            if self.io.output_truncated {
                break;
            }
        }
        Ok(())
    }

    fn pause(&mut self, _line: i64) -> Result<(), String> {
        self.input().map(|_| ())
    }

    fn date_time(&mut self) -> Result<String, String> {
        let now = gtk::glib::DateTime::now_local().map_err(|error| error.to_string())?;
        now.format("%d/%m/%y %H:%M:%S")
            .map(|value| value.to_string())
            .map_err(|error| error.to_string())
    }

    fn random_unit(&mut self) -> Result<f64, String> {
        self.random_state ^= self.random_state << 13;
        self.random_state ^= self.random_state >> 7;
        self.random_state ^= self.random_state << 17;
        Ok(((self.random_state as f64 + 0.5) / (u64::MAX as f64 + 1.0))
            .clamp(f64::MIN_POSITIVE, 1.0 - f64::EPSILON))
    }

    fn system_function(&mut self, name: &str, arguments: &[SystemArgument]) -> Result<f64, String> {
        self.check_stop()?;
        super::system::query(name, arguments, super::system::local_seconds)
    }

    fn execute_program(&mut self, _program: &str, _argument: f64) -> Result<i64, String> {
        self.check_stop()?;
        Err(
            "EXECUTER está indisponível na IDE. A execução de programas externos não é permitida."
                .to_owned(),
        )
    }

    fn store_record(&mut self, file: &str, key: f64, value: StoredValue) -> Result<i64, String> {
        self.check_stop()?;
        super::records::store(self.io, file, key, value)
    }

    fn load_record(&mut self, file: &str, key: f64) -> Result<(i64, Option<StoredValue>), String> {
        self.check_stop()?;
        super::records::load(self.io, file, key)
    }

    fn delete_records(&mut self, file: &str, key: Option<f64>) -> Result<i64, String> {
        self.check_stop()?;
        super::records::delete(self.io, file, key)
    }

    fn declare_graphic(&mut self, name: &str, kind: GraphicType) -> Result<GraphicValue, String> {
        self.check_stop()?;
        self.graphics.declare(name, kind)
    }

    fn define_motif(&mut self, code: &str, form: &GraphicValue) -> Result<(), String> {
        self.check_stop()?;
        self.graphics.define_motif(code, form)
    }

    fn graphics_function(
        &mut self,
        name: &str,
        arguments: &[GraphicsArgument],
    ) -> Result<GraphicsResult, String> {
        self.check_stop()?;
        self.graphics.function(name, arguments)
    }

    fn graphics_operator(
        &mut self,
        operator: char,
        left: &GraphicValue,
        right: &GraphicValue,
    ) -> Result<GraphicValue, String> {
        self.check_stop()?;
        self.graphics.operator(operator, left, right)
    }

    fn graphics_command(
        &mut self,
        name: &str,
        arguments: &[GraphicsArgument],
    ) -> Result<(), String> {
        self.check_stop()?;
        if let Some(frame) = self.graphics.command(name, arguments)? {
            self.present_graphics(frame)?;
        }
        Ok(())
    }

    fn load_procedure_source(&mut self, name: &str) -> Result<Option<String>, String> {
        self.check_stop()?;
        let path = format!("{name}.lse");
        if self.io.project_root.is_none() {
            return Ok(None);
        }
        let Some(lines) = self.io.read_data_file(&path)? else {
            return Ok(None);
        };
        let source = lines.join("\n");
        if self.io.debugging {
            let resolved = self.io.safe_data_path(&path)?;
            add_names(&mut self.names, &source);
            self.sources
                .insert(name.to_owned(), (resolved, Arc::from(source.as_str())));
        }
        Ok(Some(source))
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: diagnostic.message,
                location: Some((diagnostic.span.line.max(1), diagnostic.span.column.max(1))),
            })
            .collect::<Vec<_>>()
    })?;
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;
    // Source copies and spelling lookup are only used in debugger snapshots.
    let debug_source: Arc<str> = if io.debugging {
        Arc::from(source)
    } else {
        Arc::from("")
    };
    let names = if io.debugging {
        let mut names = HashMap::new();
        add_names(&mut names, source);
        names
    } else {
        HashMap::new()
    };
    let mut interpreter = Interpreter::new(LseHost {
        io,
        random_state: seed,
        sources: HashMap::new(),
        source: debug_source,
        names,
        last_debug_step: None,
        graphics: Default::default(),
        graphics_started: false,
    });
    let result = interpreter.run(&program).map(|_| ());
    let location = interpreter.last_error_location().and_then(|location| {
        matches!(location.source, potoo_lse_interpreter::DebugSource::Main)
            .then_some((location.source_line, 1))
    });
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            interpreter.host_mut().io.stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            location,
        }]
    })
}

fn add_names(names: &mut HashMap<String, String>, source: &str) {
    for name in source
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|name| !name.is_empty())
    {
        names
            .entry(name.to_ascii_lowercase())
            .or_insert_with(|| name.to_owned());
    }
}

fn debug_value(value: &potoo_lse_interpreter::DebugValue) -> String {
    use potoo_lse_interpreter::DebugValue;
    match value {
        DebugValue::Uninitialized => "—".into(),
        DebugValue::Real(n) => n.to_string(),
        DebugValue::Text { value, truncated } => {
            format!("{value}{}", if *truncated { "…" } else { "" })
        }
        DebugValue::Boolean(value) => {
            if *value {
                ".VRAI.".into()
            } else {
                ".FAUX.".into()
            }
        }
        DebugValue::Procedure(name) => name.clone(),
        DebugValue::Graphic(value) => format!("{value:?}"),
        DebugValue::Array {
            dimensions,
            element_type,
        } => format!(
            "{element_type} [{}]",
            dimensions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

// Sample both ends of large tables while keeping the debugger snapshot bounded.
pub(super) fn sample_indices(dimensions: &[usize], limit: usize) -> Vec<Vec<usize>> {
    if dimensions.is_empty() || dimensions.contains(&0) || limit == 0 {
        return Vec::new();
    }
    let Some(count) = dimensions.iter().try_fold(1usize, |n, d| n.checked_mul(*d)) else {
        return Vec::new();
    };
    let sampled = count.min(limit);
    let first = if count <= limit {
        sampled
    } else {
        sampled.div_ceil(2)
    };
    (0..sampled)
        .map(|position| {
            let mut offset = if position < first {
                position
            } else {
                count - (sampled - position)
            };
            let mut index = vec![0; dimensions.len()];
            for (value, dimension) in index.iter_mut().zip(dimensions).rev() {
                *value = offset % dimension + 1;
                offset /= dimension;
            }
            index
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::features::execution::ControlAction;

    #[test]
    fn lse_graphics_observe_stop_before_reporting_unavailability() {
        let (events, _events_rx) = mpsc::sync_channel(1);
        let (_input_tx, input) = mpsc::channel();
        let (control_tx, control) = mpsc::channel();
        control_tx.send(ControlAction::Stop).unwrap();
        let mut io = WorkerIo {
            events,
            input,
            control,
            pending_action: None,
            debugging: false,
            project_root: None,
            document_path: None,
            robot_world: Default::default(),
            cancellable: gtk::gio::Cancellable::new(),
            output_bytes: 0,
            output_pending: String::new(),
            output_truncated: false,
            stopped: false,
        };
        let mut host = LseHost {
            io: &mut io,
            random_state: 1,
            sources: HashMap::new(),
            source: Arc::from(""),
            names: HashMap::new(),
            last_debug_step: None,
            graphics: Default::default(),
            graphics_started: false,
        };
        assert_eq!(
            host.declare_graphic("F", GraphicType::Form),
            Err(STOP_SENTINEL.to_owned())
        );
        control_tx.send(ControlAction::Stop).unwrap();
        assert_eq!(
            host.system_function("TEM", &[]),
            Err(STOP_SENTINEL.to_owned())
        );
        control_tx.send(ControlAction::Stop).unwrap();
        assert_eq!(
            host.execute_program("programa", 1.0),
            Err(STOP_SENTINEL.to_owned())
        );
        assert!(host.io.stopped);
    }

    #[test]
    fn external_programs_are_blocked_and_a_new_session_can_run() {
        use crate::features::execution::{ExecutionEvent, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        for (source, expected_error, expected_output) in [
            (
                "10 AFFICHER 'antes'\n20 EXECUTER 'programa', 1, S\n30 AFFICHER 'depois'",
                true,
                "antes",
            ),
            ("10 AFFICHER 'continua'", false, "continua"),
        ] {
            let program = start(source.to_owned(), Language::Lse, None, None, false);
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::ReplaceOutput(text) => output = text,
                    ExecutionEvent::Finished { result, stopped } => {
                        assert!(!stopped);
                        if expected_error {
                            let diagnostics = result.unwrap_err();
                            assert!(diagnostics[0].message.contains("EXECUTER"));
                            assert!(diagnostics[0].message.contains("indisponível"));
                            assert!(!output.contains("depois"));
                        } else {
                            result.unwrap();
                        }
                        assert!(output.contains(expected_output), "{output}");
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}
