use crate::features::execution::{
    ControlAction, DebuggerSnapshot, ExecutionDiagnostic, ExecutionEvent, start,
};
use crate::languages::model::Language;
use gtk::gio::prelude::CancellableExt;
use std::path::PathBuf;
use std::time::Duration;

struct Run {
    output: String,
    snapshots: Vec<DebuggerSnapshot>,
    inputs: usize,
    selections: usize,
    host_requests: usize,
    result: Result<(), Vec<ExecutionDiagnostic>>,
    stopped: bool,
}

fn run(
    source: &str,
    root: Option<PathBuf>,
    debugging: bool,
    mut action: impl FnMut(&DebuggerSnapshot) -> ControlAction,
) -> Run {
    let program = start(source.to_owned(), Language::Portugol, None, root, debugging);
    let mut output = String::new();
    let mut snapshots = Vec::new();
    let mut inputs = 0;
    let mut selections = 0;
    let mut host_requests = 0;
    for _ in 0..2000 {
        match program
            .events
            .recv_timeout(Duration::from_secs(5))
            .expect("Studio event")
        {
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::ReplaceOutput(text) => output = text,
            ExecutionEvent::ClearOutput => output.clear(),
            ExecutionEvent::Debugger(snapshot) => {
                let command = action(&snapshot);
                snapshots.push(snapshot);
                program.control.send(command).unwrap();
            }
            ExecutionEvent::InputRequested(_) => {
                inputs += 1;
                program.input.send("3".to_owned()).unwrap();
            }
            ExecutionEvent::FileSelectionRequested { .. } => {
                selections += 1;
                program.input.send(String::new()).unwrap();
            }
            ExecutionEvent::HostRequest { response, .. } => {
                host_requests += 1;
                response.send(Err("janela encerrada".to_owned())).unwrap();
            }
            ExecutionEvent::AudioRequest { response, .. } => {
                host_requests += 1;
                response.send(Err("áudio indisponível".to_owned())).unwrap();
            }
            ExecutionEvent::Finished { result, stopped } => {
                return Run {
                    output,
                    snapshots,
                    inputs,
                    selections,
                    host_requests,
                    result,
                    stopped,
                };
            }
            _ => {}
        }
    }
    program.cancellable.cancel();
    panic!("too many Studio events");
}

#[test]
fn studio_recursive_reference_and_array_debug_snapshots_match_execution() {
    let source = r#"programa {
  funcao inteiro soma(inteiro n) {
    se (n == 0) {
      retorne 0
    }
    retorne n + soma(n - 1)
  }
  funcao alterar(inteiro &valor) {
    valor = valor + 1
  }
  funcao inicio() {
    inteiro n
    inteiro valores[2] = {1, 2}
    inteiro matriz[2][2] = {{1, 2}, {3, 4}}
    leia(n)
    alterar(n)
    escreva("ação:", soma(n), "|", n, "|", valores[0], "|", matriz[1][0])
  }
}"#;
    let normal = run(source, None, false, |_| ControlAction::Continue);
    let debug = run(source, None, true, |_| ControlAction::Step);
    assert_eq!(normal.result, Ok(()));
    assert_eq!(debug.result, normal.result);
    assert_eq!(debug.output, normal.output);
    assert_eq!(debug.output, "ação:10|4|1|3");
    assert_eq!((normal.inputs, debug.inputs), (1, 1));
    assert!(!debug.stopped);
    let values_at = |line: usize, name: &str| {
        debug
            .snapshots
            .iter()
            .filter(|snapshot| snapshot.line == line)
            .filter_map(|snapshot| {
                snapshot
                    .variables
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.as_str())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(values_at(9, "valor"), ["3"]);
    assert!(values_at(6, "n").contains(&"4"));
    assert!(values_at(6, "n").contains(&"1"));
    assert_eq!(values_at(17, "n"), ["4"]);
    // The public API exposes only the textual array summary.
    assert_eq!(values_at(17, "valores"), ["[vetor]"]);
    assert_eq!(values_at(17, "matriz"), ["[vetor]"]);
}

#[test]
fn studio_stop_and_continue_do_not_repeat_effects() {
    let source =
        "programa {\n funcao inicio() {\n  escreva(\"antes\")\n  escreva(\"depois\")\n }\n}";
    let stopped = run(source, None, true, |snapshot| {
        if snapshot.line == 4 {
            ControlAction::Stop
        } else {
            ControlAction::Step
        }
    });
    assert!(stopped.stopped);
    assert_eq!(stopped.output, "antes");
    let continued = run(source, None, true, |snapshot| {
        if snapshot.line == 3 {
            ControlAction::Continue
        } else {
            ControlAction::Step
        }
    });
    assert_eq!(continued.result, Ok(()));
    assert_eq!(continued.output, "antesdepois");
    assert_eq!(continued.snapshots.last().unwrap().line, 3);
    let next = run(source, None, true, |_| ControlAction::Continue);
    assert_eq!(next.output, continued.output);
    assert!(!next.stopped);
}

#[test]
fn studio_file_selection_cancel_and_write_match_debug() {
    let root = std::env::temp_dir().join(format!(
        "potoo-studio-debug-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let source = r#"programa {
  inclua biblioteca Arquivos --> a
  funcao inicio() {
    cadeia formatos[1] = {"Texto|txt"}
    inteiro f = a.abrir_arquivo("dados.txt", a.MODO_ESCRITA)
    a.escrever_linha("ação", f)
    a.fechar_arquivo(f)
    cadeia escolhido = a.selecionar_arquivo(formatos, verdadeiro)
    escreva("[", escolhido, "]")
  }
}"#;
    let normal = run(source, Some(root.clone()), false, |_| {
        ControlAction::Continue
    });
    let normal_file = std::fs::read(root.join("dados.txt")).unwrap();
    std::fs::remove_file(root.join("dados.txt")).unwrap();
    let debug = run(source, Some(root.clone()), true, |_| ControlAction::Step);
    assert_eq!(normal.result, Ok(()));
    assert_eq!(debug.result, normal.result);
    assert_eq!(debug.output, normal.output);
    assert_eq!(debug.output, "[]");
    assert_eq!((normal.selections, debug.selections), (1, 1));
    assert_eq!(std::fs::read(root.join("dados.txt")).unwrap(), normal_file);
    assert_eq!(
        String::from_utf8(normal_file)
            .unwrap()
            .matches("ação")
            .count(),
        1
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn studio_host_and_file_errors_match_debug() {
    for source in [
        "programa {\n inclua biblioteca Arquivos --> a\n funcao inicio() {\n  a.abrir_arquivo(\"../fora.txt\", a.MODO_LEITURA)\n }\n}",
        "programa {\n inclua biblioteca Graficos --> g\n funcao inicio() {\n  g.largura_janela()\n }\n}",
        "programa {\n inclua biblioteca Sons --> s\n funcao inicio() {\n  s.carregar_som(\"som.wav\")\n }\n}",
    ] {
        let normal = run(source, None, false, |_| ControlAction::Continue);
        let debug = run(source, None, true, |_| ControlAction::Step);
        assert!(normal.result.is_err(), "{source}");
        assert_eq!(debug.result, normal.result, "{source}");
        assert_eq!(debug.output, normal.output);
        assert_eq!(debug.host_requests, normal.host_requests);
    }
}
