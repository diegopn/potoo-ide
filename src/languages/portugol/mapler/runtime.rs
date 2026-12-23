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

    use crate::features::execution::{ControlAction, ExecutionEvent, start};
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
