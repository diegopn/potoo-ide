use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, InputPrompt,
    MAX_FILE_BYTES, STOP_SENTINEL, WorkerIo,
};
use crate::languages::sl::console::SlConsole;
use potoo_sl_interpreter as sl;
use std::{
    collections::VecDeque,
    fs::{File, OpenOptions},
    io::Write,
    time::{Duration, Instant},
};

const MAX_BEEP_DURATION: Duration = Duration::from_secs(60);
const SCREEN_UPDATE_INTERVAL: Duration = Duration::from_millis(16);
const SCREEN_UPDATE_COMMAND_LIMIT: usize = 512;

struct SlOutputFile {
    file: File,
    written_bytes: u64,
}

struct SlHost<'a> {
    io: &'a mut WorkerIo,
    next_pause_reason: Option<DebugPauseReason>,
    last_location: (usize, usize),
    stdin_lines: Option<VecDeque<String>>,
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
                .map(|(name, value)| (name.clone(), value.to_string())),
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
            return lines
                .pop_front()
                .ok_or_else(|| "fim do arquivo de entrada do SL".to_owned());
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
            "beep" => {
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
                if frequency != 0.0 {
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
            "cls" => {
                if self.stdout_file.is_none() {
                    self.console.clear();
                    self.io.clear_output();
                    self.reset_screen_updates();
                }
                Ok(sl::HostResponse::default())
            }
            "eof" => Ok(value_response(sl::Value::Boolean(
                self.stdin_lines.as_ref().is_some_and(VecDeque::is_empty),
            ))),
            "get_color" => {
                let (foreground, background) = self.console.color();
                Ok(out_response(foreground, background))
            }
            "get_curpos" => {
                let (row, column) = self.console.position();
                Ok(out_response(row as i64, column as i64))
            }
            "get_scrsize" => {
                let (rows, columns) = self.console.screen_size();
                Ok(out_response(rows as i64, columns as i64))
            }
            "readkey" => {
                self.flush_screen_update();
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
                    return Ok(value_response(sl::Value::Boolean(true)));
                }
                match self.io.read_data_file(path)? {
                    Some(lines) => {
                        self.stdin_lines = Some(lines.into());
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
                let mut options = OpenOptions::new();
                options.write(true).create(true).append(append);
                if !append {
                    options.truncate(true);
                }
                match options.open(path) {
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
                line: diagnostic.span.line,
                column: diagnostic.span.column,
            })
            .collect::<Vec<_>>()
    })?;

    let mut interpreter = sl::Interpreter::new(SlHost {
        io,
        next_pause_reason: None,
        last_location: (1, 1),
        stdin_lines: None,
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
            line: location.0,
            column: location.1,
        }]
    })
}
