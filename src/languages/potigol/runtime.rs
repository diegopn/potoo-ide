use crate::features::execution::HostValue;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, HostRequest, InputPrompt,
    STOP_SENTINEL, WorkerIo,
};
use potoo_potigol_interpreter as potigol;

impl potigol::RuntimeIo for WorkerIo {
    fn write(&mut self, text: &str) {
        self.write_limited(text);
    }

    fn read_line(&mut self, prompt: &potigol::InputPrompt) -> Result<String, String> {
        self.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: Some(
                match prompt.data_type {
                    potigol::DataType::Integer => "inteiro",
                    potigol::DataType::Real => "real",
                    potigol::DataType::Text => "texto",
                    potigol::DataType::Character => "caractere",
                    potigol::DataType::Logical => "lógico",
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

    fn wait(&mut self, duration: Duration) -> Result<(), String> {
        let started = std::time::Instant::now();
        loop {
            if self.should_stop() {
                return Err(STOP_SENTINEL.to_owned());
            }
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
                Ok(action) => self.pending_action = Some(action),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.stopped = true;
                    return Err(STOP_SENTINEL.to_owned());
                }
            }
        }
    }

    fn jerimum_request(
        &mut self,
        request: potigol::JerimumRequest,
    ) -> Result<potigol::JerimumValue, String> {
        fn to_host(value: potigol::JerimumValue) -> HostValue {
            match value {
                potigol::JerimumValue::Null => HostValue::Null,
                potigol::JerimumValue::Integer(value) => HostValue::Integer(value),
                potigol::JerimumValue::Real(value) => HostValue::Real(value),
                potigol::JerimumValue::Logical(value) => HostValue::Logical(value),
                potigol::JerimumValue::String(value) => HostValue::String(value),
                potigol::JerimumValue::Array(values) => {
                    HostValue::Array(values.into_iter().map(to_host).collect())
                }
            }
        }
        fn from_host(value: HostValue) -> potigol::JerimumValue {
            match value {
                HostValue::Null => potigol::JerimumValue::Null,
                HostValue::Integer(value) => potigol::JerimumValue::Integer(value),
                HostValue::Real(value) => potigol::JerimumValue::Real(value),
                HostValue::Logical(value) => potigol::JerimumValue::Logical(value),
                HostValue::Character(value) => potigol::JerimumValue::String(value.to_string()),
                HostValue::String(value) => potigol::JerimumValue::String(value),
                HostValue::Array(values) => {
                    potigol::JerimumValue::Array(values.into_iter().map(from_host).collect())
                }
            }
        }

        match request {
            potigol::JerimumRequest::Graphics {
                function,
                arguments,
            } => {
                let request = if function == "iniciar_modo_grafico" {
                    HostRequest::JerimumPreviewStart
                } else {
                    HostRequest::Graphics {
                        function,
                        arguments: arguments.into_iter().map(to_host).collect(),
                    }
                };
                self.request_host(request).map(from_host)
            }
            potigol::JerimumRequest::Audio {
                function,
                arguments,
            } => {
                let command =
                    crate::languages::potigol::jerimum::audio::command(&function, &arguments)?;
                self.request_audio_host(command)
                    .map(crate::languages::potigol::jerimum::audio::response)
            }
            potigol::JerimumRequest::WindowIsOpen => {
                match self.request_host(HostRequest::GraphicsWindowIsOpen)? {
                    HostValue::Logical(value) => Ok(potigol::JerimumValue::Logical(value)),
                    _ => Err("resposta inválida do host para o estado da janela".to_owned()),
                }
            }
            potigol::JerimumRequest::KeyPressed { key } => {
                match self.request_host(HostRequest::KeyboardKeyPressed(key))? {
                    HostValue::Logical(value) => Ok(potigol::JerimumValue::Logical(value)),
                    _ => Err("resposta inválida do host para o teclado".to_owned()),
                }
            }
            potigol::JerimumRequest::MouseButtonPressed { button } => {
                match self.request_host(HostRequest::MouseButtonPressed(button))? {
                    HostValue::Logical(value) => Ok(potigol::JerimumValue::Logical(value)),
                    _ => Err("resposta inválida do host para o mouse".to_owned()),
                }
            }
            potigol::JerimumRequest::MousePosition => {
                self.request_host(HostRequest::MousePosition).map(from_host)
            }
            potigol::JerimumRequest::ReadFileLines { path } => {
                let lines = self
                    .read_data_file(&path)?
                    .ok_or_else(|| "arquivo de dados indisponível".to_owned())?;
                Ok(potigol::JerimumValue::Array(
                    lines
                        .into_iter()
                        .map(potigol::JerimumValue::String)
                        .collect(),
                ))
            }
        }
    }

    fn is_debugging(&self) -> bool {
        self.debugging
    }

    fn on_execution_event(
        &mut self,
        event: &potigol::ExecutionEvent,
    ) -> Result<potigol::ControlAction, String> {
        let reason = event.pause_reason.map(|reason| match reason {
            potigol::PauseReason::Debugger => DebugPauseReason::Debug,
            potigol::PauseReason::Step => DebugPauseReason::Step,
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
        Ok(match action {
            ControlAction::Continue => potigol::ControlAction::Continue,
            ControlAction::Step => potigol::ControlAction::Step,
            ControlAction::Stop => potigol::ControlAction::Stop,
        })
    }
}

fn convert_potigol_diagnostics(diagnostics: Vec<potigol::Diagnostic>) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind: match diagnostic.kind {
                potigol::DiagnosticKind::Lexical => DiagnosticKind::Lexical,
                potigol::DiagnosticKind::Syntax => DiagnosticKind::Syntax,
                potigol::DiagnosticKind::Type => DiagnosticKind::Type,
                potigol::DiagnosticKind::Runtime => DiagnosticKind::Runtime,
            },
            message: diagnostic.message,
            location: Some((diagnostic.span.start.line, diagnostic.span.start.column)),
        })
        .collect()
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    potigol::execute(source, io).map_err(convert_potigol_diagnostics)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    use crate::features::execution::{
        ControlAction, ExecutionEvent, HostRequest, HostValue, start,
    };
    use crate::features::media::audio::{AudioCommand, AudioResponse};
    use crate::languages::model::Language;

    struct ProjectDirectory(PathBuf);

    impl ProjectDirectory {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "potoo-jerimum-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for ProjectDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn jerimum_starter_moves_and_draws_with_host_input() {
        let source = crate::languages::potigol::jerimum::examples::SAMPLE;
        let program = start(source.into(), Language::Potigol, None, None, false);
        let mut frames = 0;
        let mut preview = false;
        let mut moved = false;
        let mut text = false;
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::HostRequest { request, response } => {
                    let value = match request {
                        HostRequest::JerimumPreviewStart => {
                            preview = true;
                            HostValue::Null
                        }
                        HostRequest::GraphicsWindowIsOpen => {
                            frames += 1;
                            HostValue::Logical(frames <= 2)
                        }
                        HostRequest::KeyboardKeyPressed(key) => HostValue::Logical(key == 68),
                        HostRequest::Graphics {
                            function,
                            arguments,
                        } => {
                            if function == "desenhar_retangulo" {
                                moved = matches!(
                                    arguments.as_slice(),
                                    [HostValue::Real(x), HostValue::Real(y), ..]
                                        if *x == 152.0 && *y == 84.0
                                );
                            }
                            if function == "desenhar_texto" {
                                text = true;
                            }
                            HostValue::Null
                        }
                        request => panic!("unexpected request: {request:?}"),
                    };
                    response.send(Ok(value)).unwrap();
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
        assert!(
            preview && moved && text,
            "preview={preview}, moved={moved}, text={text}"
        );
        assert_eq!(frames, 3);
    }

    #[test]
    fn jerimum_reads_only_project_files() {
        let project = ProjectDirectory::new();
        fs::write(project.0.join("dados.txt"), "primeira\nsegunda\n").unwrap();
        for (path, allowed) in [("dados.txt", true), ("../fora.txt", false)] {
            let source = format!("use \"jerimum\"\nescreva Arquivo.leia(\"{path}\")");
            let program = start(
                source,
                Language::Potigol,
                None,
                Some(project.0.clone()),
                false,
            );
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::LineChanged(_) => {}
                    ExecutionEvent::Finished { result, stopped } => {
                        assert!(!stopped);
                        assert_eq!(result.is_ok(), allowed);
                        break;
                    }
                    event => panic!("unexpected event: {event:?}"),
                }
            }
            if allowed {
                assert_eq!(output, "[primeira, segunda]\n");
            } else {
                assert!(output.is_empty());
            }
        }
    }

    #[test]
    fn jerimum_keyboard_and_mouse_use_host_values() {
        let source = r#"use "jerimum"
tela = Tela("Entrada", 320, 200)
escreva teclado.TECLA_A
escreva mouse.BOTAO_ESQUERDO
escreva "{mouse.x},{mouse.y}"
"#;
        let program = start(source.into(), Language::Potigol, None, None, false);
        let mut output = String::new();
        let mut keys = 0;
        let mut buttons = 0;
        let mut positions = 0;
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::HostRequest { request, response } => {
                    let value = match request {
                        HostRequest::JerimumPreviewStart | HostRequest::Graphics { .. } => {
                            HostValue::Null
                        }
                        HostRequest::KeyboardKeyPressed(65) => {
                            keys += 1;
                            HostValue::Logical(true)
                        }
                        HostRequest::MouseButtonPressed(1) => {
                            buttons += 1;
                            HostValue::Logical(false)
                        }
                        HostRequest::MousePosition => {
                            positions += 1;
                            HostValue::Array(vec![HostValue::Integer(12), HostValue::Integer(34)])
                        }
                        request => panic!("unexpected request: {request:?}"),
                    };
                    response.send(Ok(value)).unwrap();
                }
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::LineChanged(_) => {}
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("unexpected event: {event:?}"),
            }
        }
        assert_eq!(output, "verdadeiro\nfalso\n12,34\n");
        assert_eq!(keys, 1);
        assert_eq!(buttons, 1);
        assert_eq!(positions, 2);
    }

    #[test]
    fn jerimum_audio_requests_are_typed_and_cancellable() {
        let source = "use \"jerimum\"\nsom = Som(\"efeito.wav\")\nsom.toque()";
        for cancel in [false, true] {
            let program = start(source.into(), Language::Potigol, None, None, false);
            let mut commands = Vec::new();
            let mut pending = None;
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::AudioRequest { command, response } => {
                        commands.push(command.clone());
                        if cancel {
                            pending = Some(response);
                            program.control.send(ControlAction::Stop).unwrap();
                        } else {
                            let reply = match command {
                                AudioCommand::Load { .. } => AudioResponse::Handle(7),
                                AudioCommand::Play { .. } => AudioResponse::Handle(7),
                                command => panic!("unexpected audio command: {command:?}"),
                            };
                            response.send(Ok(reply)).unwrap();
                        }
                    }
                    ExecutionEvent::LineChanged(_) => {}
                    ExecutionEvent::Finished { result, stopped } => {
                        assert_eq!(stopped, cancel);
                        result.unwrap();
                        break;
                    }
                    event => panic!("unexpected event: {event:?}"),
                }
            }
            drop(pending);
            let mut expected = vec![AudioCommand::Load {
                path: "efeito.wav".to_owned(),
                cache_by_path: true,
            }];
            if !cancel {
                expected.push(AudioCommand::Play {
                    handle: 7,
                    repeat: false,
                });
            }
            assert_eq!(commands, expected);
        }
    }
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod classic_runtime_tests;
