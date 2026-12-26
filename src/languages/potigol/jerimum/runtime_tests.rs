use std::time::Duration;

use potoo_potigol_interpreter::{
    ControlAction, Diagnostic, ExecutionEvent, InputPrompt, JerimumRequest, JerimumValue,
    RuntimeIo, execute,
};

const GAME: &str = r#"use "jerimum"
var quadros := 0
var desenhos := 0
atualize(): Nada
  quadros := quadros + 1
fim
texto(g: Graphics2D): Nada
  desenhos := desenhos + 1
  g.drawLine(1, 2, 3, 4)
fim
desenhe(): Nada
  Desenho.incluir(3, texto)
  Fonte(12).desenhe("olá", 20.0, 30.0, 2)
fim
jogo.iniciar("Teste", 320, 200, atualize, desenhe, 60)
escreva "{quadros}:{desenhos}"
"#;

#[derive(Debug, PartialEq)]
enum Effect {
    Request(JerimumRequest),
    Input,
    Wait(Duration),
}

#[derive(Default)]
struct Host {
    effects: Vec<Effect>,
    output: String,
    events: Vec<ExecutionEvent>,
    frames: usize,
    debug: bool,
    step: bool,
    stop_line: Option<usize>,
    fail_graphics: bool,
    stop_wait: bool,
}

impl RuntimeIo for Host {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        self.effects.push(Effect::Input);
        Ok("4".to_owned())
    }

    fn wait(&mut self, duration: Duration) -> Result<(), String> {
        self.effects.push(Effect::Wait(duration));
        if self.stop_wait {
            Err("execução interrompida".to_owned())
        } else {
            Ok(())
        }
    }

    fn is_debugging(&self) -> bool {
        self.debug
    }

    fn on_execution_event(&mut self, event: &ExecutionEvent) -> Result<ControlAction, String> {
        self.events.push(event.clone());
        Ok(if self.stop_line == Some(event.location.line) {
            ControlAction::Stop
        } else if self.step {
            ControlAction::Step
        } else {
            ControlAction::Continue
        })
    }

    fn jerimum_request(&mut self, request: JerimumRequest) -> Result<JerimumValue, String> {
        let response = match &request {
            JerimumRequest::WindowIsOpen => {
                self.frames += 1;
                JerimumValue::Logical(self.frames <= 2)
            }
            JerimumRequest::Graphics { function, .. }
                if self.fail_graphics && function == "desenhar_linha" =>
            {
                return Err("superfície indisponível".to_owned());
            }
            _ => JerimumValue::Null,
        };
        self.effects.push(Effect::Request(request));
        Ok(response)
    }
}

fn run(host: &mut Host, source: &str) -> Result<(), Vec<Diagnostic>> {
    execute(source, host)
}

#[test]
fn jerimum_game_continue_preserves_host_effects_and_output() {
    let mut normal = Host::default();
    let mut debug = Host {
        debug: true,
        ..Host::default()
    };
    run(&mut normal, GAME).unwrap();
    run(&mut debug, GAME).unwrap();
    assert_eq!(normal.output, "2:1\n");
    assert_eq!(debug.output, normal.output);
    assert_eq!(debug.effects, normal.effects);
    assert_eq!(normal.frames, 3);
    assert_eq!(debug.events.len(), 1);
    let requests: Vec<_> = normal
        .effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Request(JerimumRequest::Graphics { function, .. }) => Some(function.as_str()),
            Effect::Request(JerimumRequest::WindowIsOpen) => Some("window"),
            Effect::Wait(_) => Some("wait"),
            Effect::Input => Some("input"),
            _ => None,
        })
        .collect();
    assert_eq!(
        &requests[..2],
        &["iniciar_modo_grafico", "definir_dimensoes_janela"]
    );
    assert_eq!(requests.iter().filter(|&&name| name == "window").count(), 3);
    assert_eq!(requests.iter().filter(|&&name| name == "wait").count(), 2);
    assert!(requests.contains(&"desenhar_linha"));
}

#[test]
fn jerimum_game_pinned_step_ends_after_one_frame() {
    // The pinned interpreter exits its game loop when stepping is enabled.
    let mut debug = Host {
        debug: true,
        step: true,
        ..Host::default()
    };
    run(&mut debug, GAME).unwrap();
    assert_eq!(debug.frames, 1);
    assert!(debug.output.starts_with("1:"));
    assert!(debug.events.iter().any(|event| event.location.line == 5));
    assert!(
        !debug
            .effects
            .iter()
            .any(|effect| matches!(effect, Effect::Wait(_)))
    );
}

#[test]
fn jerimum_stop_in_graphics_callback_prevents_later_effects() {
    let mut debug = Host {
        debug: true,
        step: true,
        stop_line: Some(9),
        ..Host::default()
    };
    let errors = run(&mut debug, GAME).unwrap_err();
    assert!(errors[0].message.contains("interrompida"));
    assert_eq!(debug.events.last().unwrap().location.line, 9);
    assert!(debug.output.is_empty());
    assert!(!debug.effects.iter().any(|effect| matches!(
        effect, Effect::Request(JerimumRequest::Graphics { function, .. }) if function == "desenhar_linha"
    )));
}

#[test]
fn jerimum_host_failure_retains_runtime_location() {
    let mut host = Host {
        fail_graphics: true,
        ..Host::default()
    };
    let errors = run(&mut host, GAME).unwrap_err();
    assert_eq!(
        errors[0].kind,
        potoo_potigol_interpreter::DiagnosticKind::Runtime
    );
    assert_eq!(errors[0].span.start.line, 9);
    assert_eq!(errors[0].message, "superfície indisponível");
    assert!(host.output.is_empty());
}

#[test]
fn jerimum_wait_failure_and_classic_input_do_not_duplicate_effects() {
    let mut host = Host {
        stop_wait: true,
        ..Host::default()
    };
    assert!(run(&mut host, GAME).is_err());
    assert_eq!(
        host.effects
            .iter()
            .filter(|e| matches!(e, Effect::Wait(_)))
            .count(),
        1
    );
    assert!(host.output.is_empty());

    let source =
        "# comentário\n\ntexto = \"ação # [ ]\"\nn = leia_inteiro\nescreva \"{texto} {n}\"";
    let mut normal = Host::default();
    let mut debug = Host {
        debug: true,
        ..Host::default()
    };
    run(&mut normal, source).unwrap();
    run(&mut debug, source).unwrap();
    assert_eq!(normal.output, "ação # [ ] 4\n");
    assert_eq!(debug.output, normal.output);
    assert_eq!(normal.effects, vec![Effect::Input]);
    assert_eq!(debug.effects, normal.effects);
}
