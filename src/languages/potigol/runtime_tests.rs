use std::time::Duration;

use crate::features::execution::{
    ControlAction, DebugPauseReason, DebuggerSnapshot, ExecutionDiagnostic, ExecutionEvent,
    InputPrompt, start,
};
use crate::languages::model::Language;

struct Observation {
    output: String,
    prompts: Vec<InputPrompt>,
    snapshots: Vec<DebuggerSnapshot>,
    result: Result<(), Vec<ExecutionDiagnostic>>,
    stopped: bool,
}

fn observe(
    source: &str,
    debugging: bool,
    input: &[&str],
    actions: &[ControlAction],
) -> Observation {
    let program = start(source.to_owned(), Language::Potigol, None, None, debugging);
    let mut output = String::new();
    let mut prompts = Vec::new();
    let mut snapshots = Vec::new();
    let mut input = input.iter();
    let mut actions = actions.iter();
    loop {
        match program
            .events
            .recv_timeout(Duration::from_secs(5))
            .expect("Potigol event")
        {
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::InputRequested(prompt) => {
                prompts.push(prompt);
                program
                    .input
                    .send(input.next().expect("unexpected input").to_string())
                    .unwrap();
            }
            ExecutionEvent::Debugger(snapshot) => {
                snapshots.push(snapshot);
                program
                    .control
                    .send(*actions.next().unwrap_or(&ControlAction::Step))
                    .unwrap();
            }
            ExecutionEvent::LineChanged(_) | ExecutionEvent::InputPromptCancelled => {}
            ExecutionEvent::Finished { result, stopped } => {
                return Observation {
                    output,
                    prompts,
                    snapshots,
                    result,
                    stopped,
                };
            }
            event => panic!("unexpected Potigol event: {event:?}"),
        }
    }
}

fn value<'a>(snapshot: &'a DebuggerSnapshot, name: &str) -> Option<&'a str> {
    snapshot
        .variables
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn potigol_debug_preserves_execution_and_typed_input() {
    let fixtures = [
        (
            "x = 10\ndef f(x: Inteiro): Inteiro\n  y = (z => z + x)(2)\n  y\nfim\nf(3)\nescreva x",
            vec![],
        ),
        (
            "f(n: Inteiro): Inteiro = escolha n\n caso 0 => 0\n caso x => x + f(x - 1)\nfim\nescreva f(3)",
            vec![],
        ),
        (
            "var xs := Lista.mutável(2, 1)\nxs.atualize(0, 9)\nvar vazio := []\nescreva xs\nescreva vazio",
            vec![],
        ),
        (
            "tipo Ponto\n  x: Inteiro\n  y: Inteiro\nfim\np = Ponto(1, 2)\nescreva p",
            vec![],
        ),
        (
            "# comentário\n\ntexto = \"á, // # [ ]\"\nn = leia_inteiro\nescreva \"{texto} {n}\"",
            vec!["4"],
        ),
        ("n = 0\nescreva 1 div n", vec![]),
    ];
    for (source, input) in fixtures {
        for _ in 0..2 {
            let normal = observe(source, false, &input, &[]);
            let debug = observe(source, true, &input, &[]);
            assert_eq!(debug.output, normal.output, "{source}");
            assert_eq!(debug.prompts, normal.prompts, "{source}");
            assert_eq!(debug.result, normal.result, "{source}");
            assert!(!normal.stopped && !debug.stopped);
            assert!(!debug.snapshots.is_empty(), "{source}");
            assert_eq!(
                debug.snapshots[0].pause_reason,
                Some(DebugPauseReason::Debug),
                "{source}: {:?}",
                normal.result
            );
            assert!(
                debug
                    .snapshots
                    .iter()
                    .skip(1)
                    .all(|s| s.pause_reason == Some(DebugPauseReason::Step))
            );
        }
    }
}

#[test]
fn potigol_debug_snapshots_preserve_shadowing_and_collection_values() {
    let source = "x = 10\ndef f(x: Inteiro): Inteiro\n  y = (z => z + x)(2)\n  y\nfim\nescreva f(3)\nescreva x";
    let result = observe(source, true, &[], &[]);
    result.result.unwrap();
    assert_eq!(result.output, "5\n10\n");
    let inside = result.snapshots.iter().find(|s| s.line == 4).unwrap();
    assert_eq!(value(inside, "x"), Some("3"));
    assert_eq!(value(inside, "y"), Some("5"));
    let outside = result.snapshots.iter().find(|s| s.line == 7).unwrap();
    assert_eq!(value(outside, "x"), Some("10"));

    let result = observe(
        "var xs := Lista.mutável(2, 1)\nxs.atualize(0, 9)\nvar vazio := []\nescreva xs\nescreva vazio",
        true,
        &[],
        &[],
    );
    result.result.unwrap();
    assert_eq!(
        value(result.snapshots.iter().find(|s| s.line == 2).unwrap(), "xs"),
        Some("[1, 1]")
    );
    let after = result.snapshots.iter().find(|s| s.line == 4).unwrap();
    assert_eq!(value(after, "xs"), Some("[9, 1]"));
    assert_eq!(value(after, "vazio"), Some("[]"));
}

#[test]
fn potigol_debug_continue_and_stop_end_nested_execution() {
    let source = "def f(x: Inteiro): Inteiro\n  y = x + 1\n  y\nfim\nescreva f(2)\nescreva 99";
    let continued = observe(source, true, &[], &[ControlAction::Continue]);
    continued.result.unwrap();
    assert_eq!(continued.output, "3\n99\n");
    assert_eq!(continued.snapshots.len(), 1);

    let stopped = observe(
        source,
        true,
        &[],
        &[
            ControlAction::Step,
            ControlAction::Step,
            ControlAction::Stop,
        ],
    );
    assert!(stopped.stopped);
    assert!(stopped.result.is_ok());
    assert_eq!(stopped.snapshots.last().unwrap().line, 2);
    assert!(stopped.output.is_empty());
}
