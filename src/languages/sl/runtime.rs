use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, InputPrompt,
    MAX_FILE_BYTES, STOP_SENTINEL, WorkerIo, open_regular_write,
};
use crate::languages::sl::console::SlConsole;
use potoo_sl_interpreter as sl;
use std::{
    collections::VecDeque,
    fs::File,
    io::Write,
    time::{Duration, Instant},
};

const MAX_BEEP_DURATION: Duration = Duration::from_secs(60);
const SCREEN_UPDATE_INTERVAL: Duration = Duration::from_millis(16);
const SCREEN_UPDATE_COMMAND_LIMIT: usize = 512;

// The host receives values, not reference identities or a call stack. Show the
// actual visible values without expanding arbitrarily large nested arrays.
fn debug_value(value: &sl::Value) -> String {
    fn preview_indices(len: usize) -> impl Iterator<Item = Option<usize>> {
        let split = if len > 12 { 9 } else { len };
        (0..split)
            .map(Some)
            .chain((len > 12).then_some(None))
            .chain((if len > 12 { len - 3 } else { len }..len).map(Some))
    }

    fn append(value: &sl::Value, out: &mut String, remaining: &mut usize, depth: usize) {
        fn push(out: &mut String, remaining: &mut usize, text: &str) {
            for character in text.chars() {
                if *remaining == 0 {
                    break;
                }
                out.push(character);
                *remaining -= 1;
            }
        }
        if *remaining == 0 {
            return;
        }
        match value {
            sl::Value::Array(values) | sl::Value::ArrayLiteral { values, .. } => {
                push(out, remaining, "[");
                if depth >= 4 {
                    push(out, remaining, "…");
                } else {
                    for (index, item) in preview_indices(values.len()).enumerate() {
                        if index > 0 {
                            push(out, remaining, ", ");
                        }
                        if let Some(item) = item {
                            append(&values[item], out, remaining, depth + 1);
                        } else {
                            push(out, remaining, &format!("… (+{})", values.len() - 12));
                        }
                        if *remaining == 0 {
                            break;
                        }
                    }
                }
                push(out, remaining, "]");
            }
            sl::Value::Record(fields) => {
                push(out, remaining, "{");
                if depth >= 4 {
                    push(out, remaining, "…");
                } else {
                    for (index, item) in preview_indices(fields.len()).enumerate() {
                        if index > 0 {
                            push(out, remaining, ", ");
                        }
                        if let Some(item) = item {
                            let (name, value) = &fields[item];
                            push(out, remaining, name);
                            push(out, remaining, ": ");
                            append(value, out, remaining, depth + 1);
                        } else {
                            push(out, remaining, &format!("… (+{})", fields.len() - 12));
                        }
                        if *remaining == 0 {
                            break;
                        }
                    }
                }
                push(out, remaining, "}");
            }
            sl::Value::String(text) if depth > 0 => {
                push(out, remaining, "\"");
                for character in text.chars() {
                    if *remaining == 0 {
                        break;
                    }
                    push(out, remaining, &character.escape_debug().to_string());
                }
                push(out, remaining, "\"");
            }
            sl::Value::String(text) => push(out, remaining, text),
            _ => push(out, remaining, &value.to_string()),
        }
    }
    let mut out = String::new();
    let mut remaining = 256;
    append(value, &mut out, &mut remaining, 0);
    if remaining == 0 {
        out.push('…');
    }
    out
}

struct SlOutputFile {
    file: File,
    written_bytes: u64,
}

struct SlHost<'a> {
    io: &'a mut WorkerIo,
    next_pause_reason: Option<DebugPauseReason>,
    last_location: (usize, usize),
    stdin_lines: Option<VecDeque<String>>,
    stdin_eof: bool,
    stdout_file: Option<SlOutputFile>,
    console: SlConsole,
    last_screen_update: Option<Instant>,
    screen_updates_since_publish: usize,
    screen_update_pending: bool,
}

impl SlHost<'_> {
    fn schedule_screen_update(&mut self) {
        self.screen_updates_since_publish = self.screen_updates_since_publish.saturating_add(1);
        let now = Instant::now();
        let should_publish = self.screen_updates_since_publish >= SCREEN_UPDATE_COMMAND_LIMIT
            || self
                .last_screen_update
                .is_none_or(|last| now.duration_since(last) >= SCREEN_UPDATE_INTERVAL);
        if should_publish {
            self.publish_screen(now);
        } else {
            self.screen_update_pending = true;
        }
    }

    fn publish_screen(&mut self, updated_at: Instant) {
        self.io.replace_output(&self.console.render());
        self.last_screen_update = Some(updated_at);
        self.screen_updates_since_publish = 0;
        self.screen_update_pending = false;
    }

    fn flush_screen_update(&mut self) {
        if self.screen_update_pending {
            self.publish_screen(Instant::now());
        }
    }

    fn reset_screen_updates(&mut self) {
        self.last_screen_update = None;
        self.screen_updates_since_publish = 0;
        self.screen_update_pending = false;
    }
}

impl SlHost<'_> {
    fn environment_beep(&mut self, arguments: &[sl::Value]) -> Result<sl::HostResponse, String> {
        self.flush_screen_update();
        let frequency = number_argument(arguments, 0).unwrap_or(500.0);
        let duration = number_argument(arguments, 1).unwrap_or(100.0);
        if !duration.is_finite() || duration < 0.0 {
            return Err("`beep` exige uma duração não negativa".to_owned());
        }
        let duration = Duration::from_millis(duration.round() as u64);
        if duration > MAX_BEEP_DURATION {
            return Err("a duração de `beep` não pode exceder 60 segundos".to_owned());
        }
        if frequency != 0.0 && self.stdout_file.is_none() {
            self.io.system_beep();
        }
        let started = Instant::now();
        while started.elapsed() < duration {
            if self.io.poll_stop() {
                self.io.stopped = true;
                return Err(STOP_SENTINEL.to_owned());
            }
            std::thread::sleep(
                duration
                    .saturating_sub(started.elapsed())
                    .min(Duration::from_millis(10)),
            );
        }
        Ok(sl::HostResponse::default())
    }

    fn environment_readkey(&mut self, arguments: &[sl::Value]) -> Result<sl::HostResponse, String> {
        self.flush_screen_update();
        if self.stdin_lines.is_some() {
            return Ok(value_response(sl::Value::Number(0.0)));
        }
        let timeout = arguments.first().map(|argument| match argument {
            sl::Value::Number(milliseconds) => {
                Duration::from_millis(milliseconds.max(0.0).round() as u64)
            }
            _ => Duration::ZERO,
        });
        let input = self.io.send_input_prompt_with_timeout(
            InputPrompt {
                variable_name: None,
                data_type: None,
                immediate_character: true,
            },
            timeout,
        );
        let key_code = match input {
            Ok(input) => input.chars().next().map_or(0, |character| character as u32),
            Err(message) if message == "tempo limite de entrada excedido" => 0,
            Err(message) => {
                if message == STOP_SENTINEL {
                    self.io.stopped = true;
                }
                return Err(message);
            }
        };
        Ok(value_response(sl::Value::Number(key_code as f64)))
    }
}

impl sl::Host for SlHost<'_> {
    fn on_line(
        &mut self,
        line: usize,
        column: usize,
        variables: &std::collections::HashMap<String, sl::Value>,
    ) -> Result<(), String> {
        self.last_location = (line, column);
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        if !self.io.debugging {
            return Ok(());
        }
        self.flush_screen_update();
        let reason = self
            .next_pause_reason
            .take()
            .unwrap_or(DebugPauseReason::Debug);
        let snapshot = WorkerIo::execution_snapshot(
            line,
            column,
            variables
                .iter()
                .map(|(name, value)| (name.clone(), debug_value(value))),
            Some(reason),
        );
        match self.io.await_action(snapshot)? {
            ControlAction::Continue => self.io.debugging = false,
            ControlAction::Step => self.next_pause_reason = Some(DebugPauseReason::Step),
            ControlAction::Stop => {
                self.io.stopped = true;
                return Err(STOP_SENTINEL.to_owned());
            }
        }
        Ok(())
    }

    fn input(&mut self) -> Result<String, String> {
        self.flush_screen_update();
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        if let Some(lines) = &mut self.stdin_lines {
            return Ok(match lines.pop_front() {
                Some(line) => line,
                None => {
                    self.stdin_eof = true;
                    String::new()
                }
            });
        }
        self.io.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: None,
            immediate_character: false,
        })
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        if let Some(output) = &mut self.stdout_file {
            let byte_count = text.len() as u64;
            if output.written_bytes.saturating_add(byte_count) > MAX_FILE_BYTES {
                return Err("arquivo de saída do SL excede o limite de 1 MiB".to_owned());
            }
            output
                .file
                .write_all(text.as_bytes())
                .map_err(|error| format!("não foi possível gravar a saída do SL: {error}"))?;
            output.written_bytes += byte_count;
        } else {
            let append_only = self.console.append_only();
            let (accepted, truncated) = if append_only {
                (self.io.write_limited(text), false)
            } else {
                self.io.write_limited_for_screen(text)
            };
            let changed = self.console.write(accepted);
            if !append_only && (changed || truncated) {
                self.schedule_screen_update();
            }
        }
        Ok(())
    }

    fn environment(
        &mut self,
        operation: &str,
        arguments: &[sl::Value],
    ) -> Result<sl::HostResponse, String> {
        match operation {
            "beep" => self.environment_beep(arguments),
            "cls" => {
                if self.stdout_file.is_none() {
                    self.console.clear();
                    self.io.clear_output();
                    self.reset_screen_updates();
                }
                Ok(sl::HostResponse::default())
            }
            "eof" => Ok(value_response(sl::Value::Boolean(
                self.stdin_lines.is_some() && self.stdin_eof,
            ))),
            "get_color" => {
                let (foreground, background) = self.console.color();
                Ok(out_response(foreground, background))
            }
            "get_curpos" => {
                if self.stdout_file.is_some() {
                    return Ok(out_response(0, 0));
                }
                let (row, column) = self.console.position();
                Ok(out_response(row as i64, column as i64))
            }
            "get_scrsize" => {
                let (rows, columns) = self.console.screen_size();
                Ok(out_response(rows as i64, columns as i64))
            }
            "readkey" => self.environment_readkey(arguments),
            "runcmd" => Err(
                "`runcmd` executa programas externos e não está disponível no Potoo IDE."
                    .to_owned(),
            ),
            "set_color" => {
                if self.stdout_file.is_none() {
                    self.console.set_color(
                        number_argument(arguments, 0).unwrap_or(0.0).trunc() as i64,
                        number_argument(arguments, 1).unwrap_or(0.0).trunc() as i64,
                    );
                }
                Ok(sl::HostResponse::default())
            }
            "set_curpos" => {
                if self.stdout_file.is_none() {
                    self.console.set_position(
                        number_argument(arguments, 0).unwrap_or(0.0).trunc() as i64,
                        number_argument(arguments, 1).unwrap_or(0.0).trunc() as i64,
                    );
                    self.schedule_screen_update();
                }
                Ok(sl::HostResponse::default())
            }
            "set_stdin" => {
                let path = string_argument(arguments, 0)?;
                if path.is_empty() {
                    self.stdin_lines = None;
                    self.stdin_eof = false;
                    return Ok(value_response(sl::Value::Boolean(true)));
                }
                match self.io.read_data_file(path)? {
                    Some(lines) => {
                        self.stdin_lines = Some(lines.into());
                        self.stdin_eof = false;
                        Ok(value_response(sl::Value::Boolean(true)))
                    }
                    None => Ok(value_response(sl::Value::Boolean(false))),
                }
            }
            "set_stdout" => {
                self.flush_screen_update();
                let path = string_argument(arguments, 0)?;
                let mode = string_argument(arguments, 1).unwrap_or("wt");
                if path.is_empty() {
                    self.stdout_file = None;
                    self.publish_screen(Instant::now());
                    return Ok(value_response(sl::Value::Boolean(true)));
                }
                if mode != "wt" && mode != "at" {
                    return Ok(value_response(sl::Value::Boolean(false)));
                }
                let path = self.io.safe_data_path(path)?;
                let append = mode == "at";
                match open_regular_write(&path, append) {
                    Ok(file) => {
                        let written_bytes = if append {
                            file.metadata()
                                .map_err(|error| {
                                    format!(
                                        "não foi possível consultar o arquivo de saída: {error}"
                                    )
                                })?
                                .len()
                        } else {
                            0
                        };
                        if written_bytes > MAX_FILE_BYTES {
                            return Ok(value_response(sl::Value::Boolean(false)));
                        }
                        self.stdout_file = Some(SlOutputFile {
                            file,
                            written_bytes,
                        });
                        Ok(value_response(sl::Value::Boolean(true)))
                    }
                    Err(_) => Ok(value_response(sl::Value::Boolean(false))),
                }
            }
            "terminar" => {
                if let Some(sl::Value::String(message)) = arguments.first() {
                    self.output(message)?;
                }
                Ok(sl::HostResponse::default())
            }
            _ => Err(format!(
                "operação de ambiente do SL não disponível: `{operation}`"
            )),
        }
    }
}

fn number_argument(arguments: &[sl::Value], index: usize) -> Option<f64> {
    match arguments.get(index) {
        Some(sl::Value::Number(value)) => Some(*value),
        _ => None,
    }
}

fn string_argument(arguments: &[sl::Value], index: usize) -> Result<&str, String> {
    match arguments.get(index) {
        Some(sl::Value::String(value)) => Ok(value),
        _ if index == 1 && arguments.len() == 1 => Ok("wt"),
        _ => Err("argumento de texto inválido para o ambiente do SL".to_owned()),
    }
}

fn value_response(value: sl::Value) -> sl::HostResponse {
    sl::HostResponse {
        value: Some(value),
        out_parameters: Vec::new(),
    }
}

fn out_response(first: i64, second: i64) -> sl::HostResponse {
    sl::HostResponse {
        value: None,
        out_parameters: vec![
            (0, sl::Value::Number(first as f64)),
            (1, sl::Value::Number(second as f64)),
        ],
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = sl::parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: diagnostic.message,
                location: Some((diagnostic.span.line, diagnostic.span.column)),
            })
            .collect::<Vec<_>>()
    })?;

    let mut interpreter = sl::Interpreter::new(SlHost {
        io,
        next_pause_reason: None,
        last_location: (1, 1),
        stdin_lines: None,
        stdin_eof: false,
        stdout_file: None,
        console: SlConsole::default(),
        last_screen_update: None,
        screen_updates_since_publish: 0,
        screen_update_pending: false,
    });
    let result = interpreter.run(&program).map(|_| ());
    let location = {
        let host = interpreter.host_mut();
        host.flush_screen_update();
        host.last_location
    };
    drop(interpreter);
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            io.stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            location: Some((location.0, location.1)),
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::execution::ExecutionEvent;
    use std::sync::mpsc;

    #[test]
    fn sl_debug_preview_preserves_nested_fields_and_bounds_expansion() {
        let value = sl::Value::Record(vec![(
            "grupo".to_owned(),
            sl::Value::Array(vec![sl::Value::Record(vec![(
                "nome".to_owned(),
                sl::Value::String("ação".to_owned()),
            )])]),
        )]);
        assert_eq!(debug_value(&value), "{grupo: [{nome: \"ação\"}]}");
        let large = sl::Value::Array(vec![sl::Value::String("é".repeat(1000)); 100]);
        let preview = debug_value(&large);
        assert!(preview.chars().count() <= 257);
        assert!(preview.ends_with('…'));
        assert!(matches!(large, sl::Value::Array(ref values) if values.len() == 100));
    }

    #[test]
    fn sl_debug_preview_shows_both_ends_and_the_omitted_count() {
        let values = (0..20).map(|n| sl::Value::Number(n as f64)).collect();
        let preview = debug_value(&sl::Value::Array(values));
        assert_eq!(preview, "[0, 1, 2, 3, 4, 5, 6, 7, 8, … (+8), 17, 18, 19]");
        let fields = (0..14)
            .map(|n| (format!("f{n}"), sl::Value::Boolean(true)))
            .collect();
        let preview = debug_value(&sl::Value::Record(fields));
        assert!(preview.contains("… (+2), f11: TRUE, f12: TRUE, f13: TRUE"));
    }

    #[derive(Default)]
    struct TraceHost {
        output: String,
        steps: Vec<(usize, Vec<(String, String)>)>,
        trace: bool,
    }

    impl sl::Host for TraceHost {
        fn input(&mut self) -> Result<String, String> {
            Ok("5".to_owned())
        }
        fn output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);
            Ok(())
        }
        fn on_line(
            &mut self,
            line: usize,
            _: usize,
            variables: &std::collections::HashMap<String, sl::Value>,
        ) -> Result<(), String> {
            if self.trace {
                let mut values: Vec<_> = variables
                    .iter()
                    .map(|(name, value)| (name.clone(), debug_value(value)))
                    .collect();
                values.sort();
                self.steps.push((line, values));
            }
            Ok(())
        }
    }

    #[test]
    fn sl_reference_recursion_trace_matches_normal_output() {
        let source = "programa rotinas\nvar\ntotal: numerico\ninicio\nleer(total)\nouter(total)\nimprimir(total)\nfin\nsubrutina outer(ref value: numerico)\nlocal: numerico\ninicio\nlocal = 20\ninner(value)\nvalue = value + 1\nfin\nsubrutina inner(ref value: numerico)\ninicio\nvalue = value + 10\nfin";
        let program = sl::parse(source).unwrap();
        let mut normal = sl::Interpreter::new(TraceHost::default());
        let mut traced = sl::Interpreter::new(TraceHost {
            trace: true,
            ..TraceHost::default()
        });
        let normal_result = normal.run(&program).unwrap();
        let traced_result = traced.run(&program).unwrap();
        assert_eq!(normal_result.variables, traced_result.variables);
        assert_eq!(normal.host().output, traced.host().output);
        assert_eq!(traced.host().output, "16");
        assert!(traced.host().steps.iter().any(|(_, values)| {
            values
                .iter()
                .any(|(name, value)| name == "total" && value == "15")
        }));
        assert!(!traced_result.variables.contains_key("local"));
    }

    fn worker_io(
        root: Option<std::path::PathBuf>,
    ) -> (
        WorkerIo,
        mpsc::Receiver<ExecutionEvent>,
        mpsc::Sender<ControlAction>,
    ) {
        let (events, receiver) = mpsc::sync_channel(32);
        let (_, input) = mpsc::channel();
        let (sender, control) = mpsc::channel();
        (
            WorkerIo {
                events,
                input,
                control,
                pending_action: None,
                debugging: false,
                project_root: root,
                document_path: None,
                robot_world: crate::features::robot::RobotWorld::default(),
                cancellable: gtk::gio::Cancellable::new(),
                output_bytes: 0,
                output_pending: String::new(),
                output_truncated: false,
                stopped: false,
            },
            receiver,
            sender,
        )
    }

    #[test]
    fn sl_file_redirection_preserves_last_line_and_disables_keyboard_and_beep() {
        let root = std::env::temp_dir().join(format!(
            "potoo-sl-environment-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("entrada.txt"), "primeira\nsegunda\n").unwrap();
        let (mut io, events, _) = worker_io(Some(root.clone()));
        let source = r#"programa ambiente
var
linha: cadena
ok: logico
linha_atual, coluna: numerico
inicio
ok = set_stdin("entrada.txt")
ok = set_stdout("saida.txt")
leer(linha)
imprimir(linha, "|", eof(), "|")
leer(linha)
imprimir(linha, "|", eof(), "|")
leer(linha)
imprimir(linha, "|", eof(), "|", readkey(), "|")
get_curpos(linha_atual, coluna)
imprimir(linha_atual, "|", coluna)
beep(440, 0)
fin"#;
        execute(source, &mut io).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("saida.txt")).unwrap(),
            "primeira|FALSE|segunda|FALSE||TRUE|0|0|0"
        );
        assert!(!events.try_iter().any(|event| matches!(
            event,
            ExecutionEvent::InputRequested(_) | ExecutionEvent::SystemBeep
        )));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn sl_readkey_wait_can_be_cancelled() {
        let (events, receiver) = mpsc::sync_channel(32);
        let (control, stop) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let (mut io, _, _) = worker_io(None);
            let (_input_sender, input) = mpsc::channel();
            io.input = input;
            io.events = events;
            io.control = stop;
            let result = execute(
                "programa teclado\ninicio\nimprimir(readkey())\nfin",
                &mut io,
            );
            (result, io.stopped)
        });
        assert!(matches!(
            receiver.recv_timeout(Duration::from_secs(5)).unwrap(),
            ExecutionEvent::InputRequested(_)
        ));
        control.send(ControlAction::Stop).unwrap();
        let (result, stopped) = worker.join().unwrap();
        assert!(stopped);
        assert!(result.unwrap_err()[0].message.contains(STOP_SENTINEL));
    }
}
