use std::sync::mpsc;
use std::time::Duration;

use super::{ControlAction, ExecutionEvent, WorkerIo, execute};
use crate::features::execution::{DebugPauseReason, DebuggerSnapshot, ExecutionDiagnostic};

struct Run {
    snapshots: Vec<DebuggerSnapshot>,
    output: String,
    prompts: Vec<crate::features::execution::InputPrompt>,
    result: Result<(), Vec<ExecutionDiagnostic>>,
    stopped: bool,
}

fn run(
    source: &'static str,
    debugging: bool,
    stop_at_input: bool,
    mut action: impl FnMut(&DebuggerSnapshot) -> ControlAction,
) -> Run {
    let (events, receiver) = mpsc::sync_channel(32);
    let (input_sender, input) = mpsc::channel();
    let (control_sender, control) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut io = WorkerIo {
            events,
            input,
            control,
            pending_action: None,
            debugging,
            project_root: None,
            document_path: None,
            robot_world: Default::default(),
            cancellable: gtk::gio::Cancellable::new(),
            output_bytes: 0,
            output_pending: String::new(),
            output_truncated: false,
            stopped: false,
        };
        let result = execute(source, &mut io);
        io.flush_output();
        (result, io.stopped)
    });
    let mut snapshots = Vec::new();
    let mut output = String::new();
    let mut prompts = Vec::new();
    loop {
        match receiver.recv_timeout(Duration::from_secs(5)) {
            Ok(ExecutionEvent::Debugger(snapshot)) => {
                let command = action(&snapshot);
                snapshots.push(snapshot);
                control_sender.send(command).unwrap();
            }
            Ok(ExecutionEvent::InputRequested(prompt)) => {
                prompts.push(prompt);
                if stop_at_input {
                    control_sender.send(ControlAction::Stop).unwrap();
                } else {
                    input_sender.send("4".to_owned()).unwrap();
                }
            }
            Ok(ExecutionEvent::Output(text)) => output.push_str(&text),
            Ok(ExecutionEvent::ClearOutput) => output.clear(),
            Ok(event) => panic!("unexpected event: {event:?}"),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("Calango worker stalled"),
        }
    }
    let (result, stopped) = worker.join().unwrap();
    Run {
        snapshots,
        output,
        prompts,
        result,
        stopped,
    }
}

#[test]
fn calango_debug_snapshots_follow_recursive_scopes_and_array_values() {
    const SOURCE: &str = "algoritmo aula;\nfuncao inteiro soma(inteiro n)\ninteiro local;\nlocal = n;\nse (n > 0) entao\nretorna local + soma(n - 1);\nfimSe\nretorna local;\nfimFuncao\nprincipal\ninteiro vetor[2];\ninteiro matriz[2][2];\nvetor[0] = 3;\nmatriz[1][0] = 7;\nescreval(soma(vetor[0]), matriz[1][0]);\nfimPrincipal";
    let normal = run(SOURCE, false, false, |_| unreachable!());
    let debug = run(SOURCE, true, false, |_| ControlAction::Step);
    assert_eq!(normal.result, debug.result);
    assert_eq!(normal.output, debug.output);
    assert_eq!(debug.output, "67\n");
    assert!(normal.snapshots.is_empty());
    assert_eq!(debug.snapshots[0].line, 11);
    assert_eq!(debug.snapshots[0].column, 1);
    assert_eq!(
        debug.snapshots[0].pause_reason,
        Some(DebugPauseReason::Debug)
    );
    assert_eq!(
        debug.snapshots[1].pause_reason,
        Some(DebugPauseReason::Step)
    );
    let before_assignment = debug.snapshots.iter().find(|s| s.line == 13).unwrap();
    assert!(
        before_assignment
            .variables
            .contains(&("vetor".into(), "0, 0".into()))
    );
    let after_assignment = debug.snapshots.iter().find(|s| s.line == 14).unwrap();
    assert!(
        after_assignment
            .variables
            .contains(&("vetor".into(), "3, 0".into()))
    );
    let recursive_locals = debug
        .snapshots
        .iter()
        .filter(|s| s.line == 4)
        .collect::<Vec<_>>();
    assert_eq!(recursive_locals.len(), 4);
    assert!(recursive_locals.iter().all(|s| {
        s.variables
            .iter()
            .filter(|(name, _)| name == "local")
            .count()
            == 1
    }));
    assert!(
        recursive_locals
            .last()
            .unwrap()
            .variables
            .contains(&("n".into(), "0".into()))
    );
    let before_output = debug.snapshots.iter().find(|s| s.line == 15).unwrap();
    assert!(
        before_output
            .variables
            .contains(&("matriz".into(), "0, 0, 7, 0".into()))
    );
}

#[test]
fn calango_stop_during_loop_and_input_isolated_from_next_session() {
    const LOOP: &str = "algoritmo aula;\nprincipal\ninteiro n;\nn = 0;\nenquanto verdadeiro faca\nn = n + 1;\nfimEnquanto\nfimPrincipal";
    let mut count = 0;
    let stopped = run(LOOP, true, false, |_| {
        count += 1;
        if count == 8 {
            ControlAction::Stop
        } else {
            ControlAction::Step
        }
    });
    assert!(stopped.stopped);
    assert_eq!(stopped.snapshots.len(), 8);
    const INPUT: &str =
        "algoritmo aula;\nprincipal\ninteiro n;\nleia(n);\nescreval(n);\nfimPrincipal";
    let stopped_input = run(INPUT, true, true, |_| ControlAction::Step);
    assert!(stopped_input.stopped);
    assert_eq!(stopped_input.prompts.len(), 1);
    assert!(stopped_input.output.is_empty());
    let next = run(INPUT, true, false, |_| ControlAction::Continue);
    let normal = run(INPUT, false, false, |_| unreachable!());
    assert_eq!(next.result, normal.result);
    assert_eq!(next.output, "4\n");
    assert_eq!(next.output, normal.output);
    assert_eq!(next.prompts, normal.prompts);
    assert_eq!(next.snapshots.len(), 1);
    assert!(!next.stopped);
}

#[test]
fn calango_debug_preserves_runtime_errors_and_source_locations() {
    const OUT_OF_BOUNDS: &str = "algoritmo aula;\nprincipal\n// ação: [ ]\n\ninteiro dados[2];\nescreval(\"ação; //\");\nescreval(dados[2]);\nfimPrincipal";
    const UNDECLARED: &str = "algoritmo aula;\nprincipal\nescreval(naoDeclarado);\nfimPrincipal";
    for source in [OUT_OF_BOUNDS, UNDECLARED] {
        let normal = run(source, false, false, |_| unreachable!());
        let debug = run(source, true, false, |_| ControlAction::Step);
        assert_eq!(normal.result, debug.result);
        assert_eq!(normal.output, debug.output);
        let errors = debug.result.unwrap_err();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].location.unwrap().0 >= 3);
    }
}
