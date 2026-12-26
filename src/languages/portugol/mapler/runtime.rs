use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, InputPrompt, WorkerIo,
};
use potoo_mapler_interpreter as mapler;

impl mapler::RuntimeIo for WorkerIo {
    fn write(&mut self, text: &str) {
        self.write_limited(text);
    }

    fn read_line(&mut self, prompt: &mapler::InputPrompt) -> Result<String, String> {
        self.send_input_prompt(InputPrompt {
            variable_name: Some(prompt.variable_name.clone()),
            data_type: Some(
                match prompt.data_type {
                    mapler::DataType::Integer => "inteiro",
                    mapler::DataType::Real => "real",
                    mapler::DataType::Logical => "lógico",
                    mapler::DataType::Chain => "cadeia",
                    mapler::DataType::Character => "caractere",
                }
                .to_owned(),
            ),
            immediate_character: false,
        })
    }

    fn should_stop(&mut self) -> bool {
        if self.poll_stop() {
            self.stopped = true;
            true
        } else {
            false
        }
    }

    fn is_debugging(&self) -> bool {
        self.debugging
    }

    fn on_execution_event(
        &mut self,
        event: &mapler::ExecutionEvent,
    ) -> Result<mapler::ControlAction, String> {
        let reason = event.pause_reason.map(|reason| match reason {
            mapler::PauseReason::Debug => DebugPauseReason::Debug,
            mapler::PauseReason::Step => DebugPauseReason::Step,
        });
        let action = self.await_action(Self::execution_snapshot(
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
            ControlAction::Continue => mapler::ControlAction::Continue,
            ControlAction::Step => mapler::ControlAction::Step,
            ControlAction::Stop => mapler::ControlAction::Stop,
        })
    }
}

fn convert_mapler_diagnostics(diagnostics: Vec<mapler::Diagnostic>) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind: match diagnostic.kind {
                mapler::DiagnosticKind::Lexical => DiagnosticKind::Lexical,
                mapler::DiagnosticKind::Syntax => DiagnosticKind::Syntax,
                mapler::DiagnosticKind::Type => DiagnosticKind::Type,
                mapler::DiagnosticKind::Runtime => DiagnosticKind::Runtime,
            },
            message: diagnostic.message,
            location: Some((diagnostic.line, diagnostic.column)),
        })
        .collect()
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    mapler::execute(source, io).map_err(convert_mapler_diagnostics)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::features::execution::{
        ControlAction, DebuggerSnapshot, ExecutionDiagnostic, ExecutionEvent, InputPrompt, start,
    };
    use crate::languages::model::Language;

    const SOURCE: &str = r#"variaveis
  i, limite, soma: inteiro;
  valores: vetor [1..3] de inteiro;
  mostrar: modulo;
inicio
  ler limite;
  soma <- 0;
  para i de 1 ate limite passo 1 faca
    valores[i] <- i * 2;
    soma <- soma + valores[i];
  fim para;
  mostrar;
fim.
modulo mostrar;
  escrever soma;
fim modulo;
"#;

    const NESTED_CALLS: &str = r#"variaveis
  x: inteiro;
  dados: vetor [2..4] de inteiro;
  a, b: modulo;
inicio
  ler dados[2];
  x <- 0;
  a;
  a;
  escrever "Olá;[]", x; // delimitadores no texto
fim.
modulo a;
  b;
  escrever dados[2];
fim modulo;
modulo b;
  x <- x + 1;
fim modulo;
"#;

    struct Run {
        output: String,
        prompts: Vec<InputPrompt>,
        pauses: Vec<DebuggerSnapshot>,
        result: Result<(), Vec<ExecutionDiagnostic>>,
        stopped: bool,
    }

    fn run(
        source: &str,
        input: &str,
        debugging: bool,
        action: impl Fn(usize) -> ControlAction,
    ) -> Run {
        let program = start(source.into(), Language::Mapler, None, None, debugging);
        let mut output = String::new();
        let mut prompts = Vec::new();
        let mut pauses = Vec::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::InputRequested(prompt) => {
                    prompts.push(prompt);
                    program.input.send(input.to_owned()).unwrap();
                }
                ExecutionEvent::Debugger(snapshot) => {
                    let command = action(snapshot.line);
                    pauses.push(snapshot);
                    program.control.send(command).unwrap();
                }
                ExecutionEvent::LineChanged(_) => {}
                ExecutionEvent::Finished { result, stopped } => {
                    return Run {
                        output,
                        prompts,
                        pauses,
                        result,
                        stopped,
                    };
                }
                event => panic!("unexpected event: {event:?}"),
            }
        }
    }

    #[test]
    fn mapler_steps_repeated_nested_calls_with_global_values() {
        let normal = run(NESTED_CALLS, "7", false, |_| unreachable!());
        let debug = run(NESTED_CALLS, "7", true, |_| ControlAction::Step);
        assert_eq!(normal.result, debug.result);
        assert!(debug.result.is_ok());
        assert!(!normal.stopped && !debug.stopped);
        assert_eq!(normal.output, "7\n7\nOlá;[]2\n");
        assert_eq!(debug.output, normal.output);
        assert_eq!(normal.prompts, debug.prompts);
        assert_eq!(debug.prompts.len(), 1);
        assert_eq!(debug.prompts[0].variable_name.as_deref(), Some("dados"));
        assert_eq!(debug.prompts[0].data_type.as_deref(), Some("inteiro"));
        assert_eq!(
            debug
                .pauses
                .iter()
                .map(|pause| (pause.line, pause.column))
                .collect::<Vec<_>>(),
            vec![
                (6, 3),
                (7, 3),
                (8, 3),
                (13, 3),
                (17, 3),
                (14, 3),
                (9, 3),
                (13, 3),
                (17, 3),
                (14, 3),
                (10, 3)
            ]
        );
        let value = |index: usize, name: &str| {
            debug.pauses[index]
                .variables
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
                .unwrap()
        };
        assert_eq!(value(0, "x"), "<não inicializada>");
        assert_eq!(
            value(1, "dados"),
            "[2:7, 3:<não inicializado>, 4:<não inicializado>]"
        );
        assert_eq!(value(4, "x"), "0");
        assert_eq!(value(5, "x"), "1");
        assert_eq!(value(8, "x"), "1");
        assert_eq!(value(9, "x"), "2");
        assert!(debug.pauses.iter().all(|pause| pause.source.is_none()));
    }

    #[test]
    fn mapler_stops_inside_module_and_restarts_with_fresh_state() {
        let stopped = run(NESTED_CALLS, "7", true, |line| {
            if line == 17 {
                ControlAction::Stop
            } else {
                ControlAction::Step
            }
        });
        assert!(stopped.stopped && stopped.result.is_ok());
        assert_eq!(stopped.pauses.last().unwrap().line, 17);
        assert!(stopped.output.is_empty());
        let resumed = run(NESTED_CALLS, "7", true, |line| {
            if line == 17 {
                ControlAction::Continue
            } else {
                ControlAction::Step
            }
        });
        assert!(!resumed.stopped && resumed.result.is_ok());
        assert_eq!(resumed.pauses.last().unwrap().line, 17);
        assert_eq!(resumed.output, "7\n7\nOlá;[]2\n");
    }

    #[test]
    fn mapler_preserves_errors_for_invalid_vector_input_and_indices() {
        for (source, input) in [
            (NESTED_CALLS.to_owned(), "inválido"),
            (NESTED_CALLS.replace("ler dados[2]", "ler dados[1]"), "7"),
            (NESTED_CALLS.replace("ler dados[2]", "ler dados[5]"), "7"),
        ] {
            let normal = run(&source, input, false, |_| unreachable!());
            let debug = run(&source, input, true, |_| ControlAction::Step);
            assert!(normal.result.is_err());
            assert_eq!(normal.result, debug.result);
            assert_eq!(normal.output, debug.output);
            assert_eq!(normal.prompts, debug.prompts);
            let diagnostic = &normal.result.as_ref().unwrap_err()[0];
            assert_eq!(
                diagnostic.kind,
                crate::features::execution::DiagnosticKind::Runtime
            );
            assert!(diagnostic.location.is_some());
        }
    }

    #[test]
    fn mapler_executes_vectors_modules_and_input_in_both_modes() {
        for debugging in [false, true] {
            let program = start(SOURCE.into(), Language::Mapler, None, None, debugging);
            let mut output = String::new();
            let mut pauses = 0;
            let mut inputs = 0;
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::InputRequested(_) => {
                        inputs += 1;
                        program.input.send("3".into()).unwrap();
                    }
                    ExecutionEvent::Debugger(_) => {
                        pauses += 1;
                        let action = if pauses == 1 {
                            ControlAction::Step
                        } else {
                            ControlAction::Continue
                        };
                        program.control.send(action).unwrap();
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
            assert_eq!(output, "12\n");
            assert_eq!(inputs, 1);
            assert_eq!(pauses, if debugging { 2 } else { 0 });
        }
    }

    #[test]
    fn mapler_cancels_pending_input() {
        let program = start(SOURCE.into(), Language::Mapler, None, None, false);
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::InputRequested(_) => {
                    program.control.send(ControlAction::Stop).unwrap();
                }
                ExecutionEvent::InputPromptCancelled | ExecutionEvent::LineChanged(_) => {}
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(stopped);
                    break;
                }
                event => panic!("unexpected event: {event:?}"),
            }
        }
    }

    #[test]
    fn mapler_reports_vector_bounds_and_invalid_input() {
        for input in ["4", "inválido"] {
            let program = start(SOURCE.into(), Language::Mapler, None, None, false);
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::InputRequested(_) => {
                        program.input.send(input.into()).unwrap();
                    }
                    ExecutionEvent::LineChanged(_) => {}
                    ExecutionEvent::Finished { result, stopped } => {
                        let diagnostics = result.expect_err("invalid input or index must fail");
                        assert!(!stopped);
                        assert_eq!(diagnostics.len(), 1);
                        assert_eq!(
                            diagnostics[0].kind,
                            crate::features::execution::DiagnosticKind::Runtime
                        );
                        break;
                    }
                    event => panic!("unexpected event: {event:?}"),
                }
            }
        }
    }
}
