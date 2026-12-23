use std::time::Duration;

use crate::features::execution::{ControlAction, ExecutionEvent, start};
use crate::languages::model::Language;

#[test]
fn lse_steps_preserve_output_and_report_values() {
    let source =
        "10 X <- 0\n20 X <- X + 1\n30 SI X < 3 ALORS ALLER EN 20\n40 AFFICHER X\n50 TERMINER";
    let mut outputs = Vec::new();
    for debugging in [false, true] {
        let program = start(source.to_owned(), Language::Lse, None, None, debugging);
        let mut output = String::new();
        let mut snapshots = Vec::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    snapshots.push(snapshot);
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
        if debugging {
            assert!(
                snapshots.iter().any(|s| {
                    s.line == 4
                        && s.variables
                            .iter()
                            .any(|(name, value)| name == "X" && value.trim_end() == "3")
                }),
                "{snapshots:?}"
            );
        } else {
            assert!(snapshots.is_empty());
        }
        outputs.push(output);
    }
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(outputs[0].trim(), "3");
}

#[test]
fn lse_normal_execution_preserves_labels_loops_and_recursive_procedures() {
    let source = "10 S <- 0\n20 I <- 1\n30 FAIRE 45 POUR I <- 1 PAS 1 JUSQUA 3\n40 S <- S + I\n45 I <- I\n50 X <- &FACT(6)\n60 AFFICHER S, ':', X\n70 TERMINER\n100 PROCEDURE &FACT(N) LOCAL N\n110 SI N = 0 ALORS RESULTAT 1 SINON RESULTAT N * &FACT(N - 1)\n120 RETOUR\n";
    let program = start(source.to_owned(), Language::Lse, None, None, false);
    let mut output = String::new();
    loop {
        match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::Finished { result, stopped } => {
                result.unwrap();
                assert!(!stopped);
                break;
            }
            event => panic!("evento inesperado: {event:?}"),
        }
    }
    assert_eq!(output.trim(), "6 :720");
}

#[test]
fn lse_stop_during_input_allows_a_fresh_session() {
    let program = start(
        "10 LIRE X\n20 AFFICHER X\n".to_owned(),
        Language::Lse,
        None,
        None,
        false,
    );
    assert!(matches!(
        program.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        ExecutionEvent::InputRequested(_)
    ));
    program.control.send(ControlAction::Stop).unwrap();
    match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
        ExecutionEvent::Finished { result, stopped } => {
            assert!(result.is_ok());
            assert!(stopped);
        }
        event => panic!("evento inesperado: {event:?}"),
    }

    let restarted = start(
        "10 AFFICHER 42\n".to_owned(),
        Language::Lse,
        None,
        None,
        false,
    );
    let mut output = String::new();
    loop {
        match restarted
            .events
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
        {
            ExecutionEvent::Output(text) => output.push_str(&text),
            ExecutionEvent::Finished { result, stopped } => {
                assert!(result.is_ok());
                assert!(!stopped);
                break;
            }
            event => panic!("evento inesperado: {event:?}"),
        }
    }
    assert_eq!(output.trim(), "42");
}

#[test]
fn lse_cpu_loop_is_bounded_by_the_interpreter_step_limit() {
    use potoo_lse_interpreter::{Host, Interpreter, parse};

    struct NoIo;
    impl Host for NoIo {
        fn input(&mut self) -> Result<String, String> {
            Err("entrada inesperada".to_owned())
        }
        fn output(&mut self, _: &str) -> Result<(), String> {
            Err("saída inesperada".to_owned())
        }
        fn newline(&mut self, _: usize) -> Result<(), String> {
            Err("saída inesperada".to_owned())
        }
        fn pause(&mut self, _: i64) -> Result<(), String> {
            Err("pausa inesperada".to_owned())
        }
        fn date_time(&mut self) -> Result<String, String> {
            Err("relógio inesperado".to_owned())
        }
        fn random_unit(&mut self) -> Result<f64, String> {
            Err("aleatoriedade inesperada".to_owned())
        }
    }
    let program = parse("10 ALLER EN 10").unwrap();
    let error = Interpreter::new(NoIo)
        .with_step_limit(20)
        .run(&program)
        .unwrap_err();
    assert!(error.message.contains("limite"));
}

#[test]
fn lse_steps_each_straight_line_statement_on_the_same_label() {
    let source = "10 X <- 0\n20 X <- 1; X <- 2; AFFICHER 'a; b', X\n30 TERMINER";
    let mut outputs = Vec::new();
    for debugging in [false, true] {
        let program = start(source.to_owned(), Language::Lse, None, None, debugging);
        let mut output = String::new();
        let mut columns = Vec::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    if snapshot.line == 2 {
                        columns.push(snapshot.column);
                    }
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
        if debugging {
            assert_eq!(columns, [1, 12, 20]);
        }
        outputs.push(output);
    }
    assert_eq!(outputs[0], outputs[1]);
    assert!(outputs[0].contains("a; b"));
}

#[test]
fn lse_tracks_straight_line_initializations_for_the_next_label() {
    let program = start(
        "10 X <- 1; Y <- 2\n20 AFFICHER X + Y".to_owned(),
        Language::Lse,
        None,
        None,
        true,
    );
    let mut found = false;
    loop {
        match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
            ExecutionEvent::Debugger(snapshot) => {
                if snapshot.line == 2 {
                    found = snapshot
                        .variables
                        .iter()
                        .any(|(name, value)| name == "Y" && value.trim() == "2");
                }
                program.control.send(ControlAction::Step).unwrap();
            }
            ExecutionEvent::Output(_) => {}
            ExecutionEvent::Finished { result, stopped } => {
                result.unwrap();
                assert!(!stopped);
                break;
            }
            event => panic!("evento inesperado: {event:?}"),
        }
    }
    assert!(found);
}
