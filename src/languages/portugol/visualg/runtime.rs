use std::fs::OpenOptions;
use std::io::Write;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, ExecutionEvent,
    InputPrompt, MAX_FILE_BYTES, STOP_SENTINEL, WorkerIo,
};
use potoo_visualg_interpreter as visualg;

pub(crate) struct VisualgHost<'a> {
    io: &'a mut WorkerIo,
    last_line: Option<usize>,
}

impl<'a> VisualgHost<'a> {
    pub(crate) fn new(io: &'a mut WorkerIo) -> Self {
        Self {
            io,
            last_line: None,
        }
    }
}

impl std::ops::Deref for VisualgHost<'_> {
    type Target = WorkerIo;
    fn deref(&self) -> &Self::Target {
        self.io
    }
}

impl std::ops::DerefMut for VisualgHost<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.io
    }
}

impl visualg::RuntimeIo for VisualgHost<'_> {
    fn write(&mut self, text: &str) {
        self.write_limited(text);
    }

    fn read_line(&mut self, prompt: &visualg::InputPrompt) -> Result<String, String> {
        self.send_input_prompt(InputPrompt {
            variable_name: Some(prompt.variable_name.clone()),
            data_type: Some(
                match prompt.data_type {
                    visualg::DataType::Integer => "inteiro",
                    visualg::DataType::Real => "real",
                    visualg::DataType::Character => "caractere",
                    visualg::DataType::Logical => "logico",
                }
                .to_owned(),
            ),
            immediate_character: false,
        })
    }

    fn clear_output(&mut self) {
        self.io.clear_output();
    }

    fn clear_screen(&mut self) {
        self.io.clear_output();
    }

    fn on_line_changed(&mut self, line: usize) {
        // Debugger events carry the same position together with the snapshot.
        if self.debugging {
            return;
        }
        if self.last_line != Some(line) {
            self.last_line = Some(line);
            let _ = self.events.send(ExecutionEvent::LineChanged(line));
        }
    }

    fn should_stop(&mut self) -> bool {
        if self.poll_stop() {
            self.stopped = true;
            true
        } else {
            false
        }
    }

    fn read_data_file(&mut self, path: &str) -> Result<Option<Vec<String>>, String> {
        WorkerIo::read_data_file(self.io, path)
    }

    fn create_data_file(&mut self, path: &str) -> Result<(), String> {
        let path = self.safe_data_path(path)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map(|_| ())
            .or_else(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    Ok(())
                } else {
                    Err(format!("não foi possível criar o arquivo: {error}"))
                }
            })
    }

    fn append_data_file_line(&mut self, path: &str, line: &str) -> Result<(), String> {
        let path = self.safe_data_path(path)?;
        let mut file = OpenOptions::new()
            .append(true)
            .open(path)
            .map_err(|error| format!("não foi possível gravar o arquivo: {error}"))?;
        let current_len = file
            .metadata()
            .map_err(|error| format!("não foi possível verificar o arquivo: {error}"))?
            .len();
        let appended_len = u64::try_from(line.len())
            .ok()
            .and_then(|length| length.checked_add(1))
            .ok_or_else(|| "arquivo de dados excede o limite de 1 MiB".to_owned())?;
        if current_len
            .checked_add(appended_len)
            .is_none_or(|length| length > MAX_FILE_BYTES)
        {
            return Err("arquivo de dados excede o limite de 1 MiB".to_owned());
        }
        writeln!(file, "{line}")
            .map_err(|error| format!("não foi possível gravar o arquivo: {error}"))
    }

    fn wait(&mut self, duration: Duration) -> Result<(), String> {
        let started = std::time::Instant::now();
        loop {
            let remaining = duration.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Ok(());
            }
            match self
                .control
                .recv_timeout(remaining.min(Duration::from_millis(40)))
            {
                Ok(ControlAction::Stop) => {
                    self.stopped = true;
                    return Err(STOP_SENTINEL.to_owned());
                }
                Ok(action) => {
                    self.pending_action = Some(action);
                    return Ok(());
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.stopped = true;
                    return Err(STOP_SENTINEL.to_owned());
                }
            }
        }
    }

    fn is_debugging(&self) -> bool {
        self.debugging
    }

    fn on_execution_event(
        &mut self,
        event: &visualg::ExecutionEvent,
    ) -> Result<visualg::ControlAction, String> {
        // The interpreter retains its initial debugging flag after Continue.
        // Only an explicit pause should suspend the host again.
        if !self.debugging && event.pause_reason.is_none() {
            return Ok(visualg::ControlAction::Continue);
        }
        let reason = event.pause_reason.map(|reason| match reason {
            visualg::PauseReason::Step => DebugPauseReason::Step,
            visualg::PauseReason::Pause => DebugPauseReason::Pause,
            visualg::PauseReason::Debug => DebugPauseReason::Debug,
        });
        let action = self.await_action(WorkerIo::execution_snapshot(
            event.location.line,
            event.location.column,
            event
                .variables
                .iter()
                .map(|variable| (variable.name.clone(), variable.value.clone())),
            reason,
        ))?;
        if action == ControlAction::Continue {
            self.debugging = false;
        }
        Ok(match action {
            ControlAction::Continue => visualg::ControlAction::Continue,
            ControlAction::Step => visualg::ControlAction::Step,
            ControlAction::Stop => visualg::ControlAction::Stop,
        })
    }
}

fn convert_visualg_diagnostics(diagnostics: Vec<visualg::Diagnostic>) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind: match diagnostic.kind {
                visualg::DiagnosticKind::Lexical => DiagnosticKind::Lexical,
                visualg::DiagnosticKind::Syntax => DiagnosticKind::Syntax,
                visualg::DiagnosticKind::Runtime => DiagnosticKind::Runtime,
            },
            message: diagnostic.message,
            location: Some((diagnostic.line, diagnostic.column)),
        })
        .collect()
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let mut host = VisualgHost::new(io);
    visualg::execute(source, &mut host).map_err(convert_visualg_diagnostics)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::features::execution::{ControlAction, ExecutionEvent, start};
    use crate::languages::model::Language;

    const SOURCE: &str = r#"algoritmo "limpeza"
var
  x: inteiro
inicio
  escreva("antes")
  leia(x)
  limpatela
  limpatela
  escreva("depois")
fimalgoritmo
"#;

    #[test]
    fn visualg_continue_releases_unpaused_statements() {
        let source = "algoritmo \"passos\"\nvar\nx: inteiro\ninicio\nx <- 1\nx <- 2\nescreva(x)\nfimalgoritmo\n";
        let program = start(source.into(), Language::Visualg, None, None, true);
        let mut snapshots = Vec::new();
        let mut output = String::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Debugger(snapshot) => {
                    snapshots.push(snapshot);
                    program.control.send(ControlAction::Continue).unwrap();
                }
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::LineChanged(_) => panic!("unexpected separate debug highlight"),
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("unexpected event: {event:?}"),
            }
        }
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].line, 5);
        assert_eq!(snapshots[0].variables, [("x".into(), "0".into())]);
        assert_eq!(output, " 2");
    }

    #[test]
    fn visualg_nested_reference_and_recursive_execution_match_debug() {
        let source = r#"algoritmo "rotinas"
var
  dados: vetor[1..2, 4..5] de inteiro
procedimento alterar(var itens: vetor[1..2, 4..5] de inteiro)
inicio
  itens[1, 4] <- 7
fimprocedimento
funcao fatorial(n: inteiro): inteiro
inicio
  se n <= 1 entao
    retorne 1
  senao
    retorne n * fatorial(n - 1)
  fimse
fimfuncao
inicio
  alterar(dados)
  escreva(dados[1, 4], "|", fatorial(3))
fimalgoritmo
"#;
        let mut outputs = Vec::new();
        for debugging in [false, true] {
            let program = start(source.into(), Language::Visualg, None, None, debugging);
            let mut output = String::new();
            let mut saw_array_update = false;
            let mut saw_parameter = false;
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Debugger(snapshot) => {
                        saw_array_update |= snapshot
                            .variables
                            .iter()
                            .any(|(name, value)| name == "dados[1,4]" && value == "7");
                        saw_parameter |= snapshot.variables.iter().any(|(name, _)| name == "n");
                        program.control.send(ControlAction::Step).unwrap();
                    }
                    ExecutionEvent::LineChanged(_) => panic!("unexpected separate debug highlight"),
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    event => panic!("unexpected event: {event:?}"),
                }
            }
            if debugging {
                assert!(saw_array_update);
                assert!(saw_parameter);
            }
            outputs.push(output);
        }
        assert_eq!(outputs[0], outputs[1]);
        assert_eq!(outputs[0], " 7| 6");
    }

    #[test]
    fn visualg_clears_output_repeatedly_in_normal_and_debug_execution() {
        for debugging in [false, true] {
            let program = start(SOURCE.into(), Language::Visualg, None, None, debugging);
            let mut visible = String::new();
            let mut clears = 0;
            let mut saw_before = false;
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => visible.push_str(&text),
                    ExecutionEvent::ClearOutput => {
                        if clears == 0 {
                            assert_eq!(visible, "antes");
                            saw_before = true;
                        } else {
                            assert!(visible.is_empty());
                        }
                        visible.clear();
                        clears += 1;
                    }
                    ExecutionEvent::InputRequested(_) => program.input.send("1".into()).unwrap(),
                    ExecutionEvent::Debugger(_) => {
                        program.control.send(ControlAction::Step).unwrap()
                    }
                    ExecutionEvent::LineChanged(_) => {}
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    event => panic!("unexpected event: {event:?}"),
                }
            }
            assert!(saw_before);
            assert_eq!(clears, 2);
            assert_eq!(visible, "depois");
        }
    }

    #[test]
    fn visualg_cancellation_before_clear_preserves_prior_output() {
        let program = start(SOURCE.into(), Language::Visualg, None, None, false);
        let mut visible = String::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => visible.push_str(&text),
                ExecutionEvent::InputRequested(_) => {
                    program.control.send(ControlAction::Stop).unwrap();
                }
                ExecutionEvent::LineChanged(_) => {}
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(stopped);
                    break;
                }
                event => panic!("unexpected event after cancellation: {event:?}"),
            }
        }
        assert_eq!(visible, "antes");
    }

    #[test]
    fn visualg_clear_discards_buffered_output() {
        let source = r#"algoritmo "buffer"
inicio
  escreva("temporário")
  limpatela
  escreva("final")
fimalgoritmo
"#;
        let program = start(source.into(), Language::Visualg, None, None, false);
        let mut visible = String::new();
        let mut clears = 0;
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => visible.push_str(&text),
                ExecutionEvent::ClearOutput => {
                    visible.clear();
                    clears += 1;
                }
                ExecutionEvent::LineChanged(_) => {}
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("unexpected event: {event:?}"),
            }
        }
        assert_eq!(clears, 1);
        assert_eq!(visible, "final");
    }
}
