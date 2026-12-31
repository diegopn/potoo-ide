use std::time::Duration;

use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, ExecutionEvent,
    InputPrompt, WorkerIo,
};
use potoo_calango_interpreter as calango;

impl calango::RuntimeIo for WorkerIo {
    fn write(&mut self, text: &str) {
        self.write_limited(text);
    }

    fn read_line(&mut self, prompt: &calango::InputPrompt) -> Result<String, String> {
        self.send_input_prompt(calango_input_prompt(prompt))
    }

    fn read_line_with_timeout(
        &mut self,
        prompt: &calango::InputPrompt,
        timeout: Duration,
    ) -> Result<String, String> {
        self.send_input_prompt_with_timeout(calango_input_prompt(prompt), Some(timeout))
    }

    fn should_stop(&mut self) -> bool {
        if self.poll_stop() {
            self.stopped = true;
            true
        } else {
            false
        }
    }

    fn clear_output(&mut self) {
        self.output_pending.clear();
        let _ = self.events.send(ExecutionEvent::ClearOutput);
    }

    fn clear_screen(&mut self) {
        self.clear_output();
    }

    fn is_debugging(&self) -> bool {
        self.debugging
    }

    fn on_execution_event(
        &mut self,
        event: &calango::ExecutionEvent,
    ) -> Result<calango::ControlAction, String> {
        let reason = event.pause_reason.map(|reason| match reason {
            calango::PauseReason::Debugger => DebugPauseReason::Debug,
            calango::PauseReason::Step => DebugPauseReason::Step,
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
            ControlAction::Continue => calango::ControlAction::Continue,
            ControlAction::Step => calango::ControlAction::Step,
            ControlAction::Stop => calango::ControlAction::Stop,
        })
    }
}

pub(crate) fn calango_input_prompt(prompt: &calango::InputPrompt) -> InputPrompt {
    InputPrompt {
        variable_name: prompt.variable_name.clone(),
        data_type: Some(
            match prompt.data_type {
                calango::DataType::Integer => "inteiro",
                calango::DataType::Real => "real",
                calango::DataType::Logical => "lógico",
                calango::DataType::Character => "caractere",
                calango::DataType::Text => "texto",
            }
            .to_owned(),
        ),
        immediate_character: prompt.data_type == calango::DataType::Character,
    }
}

fn convert_calango_diagnostics(diagnostics: Vec<calango::Diagnostic>) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind: match diagnostic.kind {
                calango::DiagnosticKind::Lexical => DiagnosticKind::Lexical,
                calango::DiagnosticKind::Syntax => DiagnosticKind::Syntax,
                calango::DiagnosticKind::Type => DiagnosticKind::Type,
                calango::DiagnosticKind::Runtime => DiagnosticKind::Runtime,
            },
            message: diagnostic.message,
            location: Some((diagnostic.line, diagnostic.column)),
        })
        .collect()
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    calango::execute(source, io).map_err(convert_calango_diagnostics)
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod session_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn worker_io() -> (WorkerIo, mpsc::Sender<String>, mpsc::Sender<ControlAction>) {
        let (events, _) = mpsc::sync_channel(32);
        let (input_sender, input) = mpsc::channel();
        let (control_sender, control) = mpsc::channel();
        (
            WorkerIo {
                events,
                input,
                control,
                pending_action: None,
                debugging: false,
                project_root: None,
                document_path: None,
                robot_world: crate::features::robot::RobotWorld::default(),
                cancellable: gtk::gio::Cancellable::new(),
                output_bytes: 0,
                output_pending: String::new(),
                output_truncated: false,
                stopped: false,
            },
            input_sender,
            control_sender,
        )
    }

    #[test]
    fn calango_routines_arrays_and_control_flow_execute_together() {
        let (mut io, _, _) = worker_io();
        let source = r#"algoritmo teste;
funcao inteiro dobro(inteiro valor)
    retorna valor * 2;
fimFuncao
procedimento acrescentar(ref inteiro total, inteiro valor)
    total = total + valor;
fimProcedimento
principal
    inteiro i, soma;
    inteiro matriz[2][2];
    soma = 0;
    para i de 0 ate 1 passo 1 faca
        matriz[i][0] = dobro(i + 1);
        acrescentar(soma, matriz[i][0]);
    fimPara
    escolha soma
        caso 6
            escreva("seis");
        outroCaso
            escreva("outro");
    fimEscolha
    faca
        soma = soma - 1;
    enquanto (soma > 4);
    se (soma == 4) entao
        escreva("|", absoluto(-3), "|", 7 mod 2);
    fimSe
fimPrincipal"#;
        execute(source, &mut io).unwrap();
        assert_eq!(io.output_pending, "seis|3|1");
    }

    #[test]
    fn calango_reports_limits_and_observes_cancellation() {
        let source =
            "algoritmo teste;\nprincipal\nenquanto verdadeiro faca\nfimEnquanto\nfimPrincipal";
        let (mut io, _, _) = worker_io();
        let options = calango::ExecutionOptions {
            max_steps: 5,
            ..Default::default()
        };
        let errors = calango::execute_with_options(source, &mut io, options).unwrap_err();
        assert!(errors[0].message.contains("limite"), "{errors:?}");

        let (mut io, _, control) = worker_io();
        control.send(ControlAction::Stop).unwrap();
        let _ = execute(source, &mut io);
        assert!(io.stopped);
    }
}
