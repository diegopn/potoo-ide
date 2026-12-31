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
            assert_eq!(columns, [4, 12, 20]);
        }
        outputs.push(output);
    }
    assert_eq!(outputs[0], outputs[1]);
    assert!(outputs[0].contains("a; b"));
}

#[test]
fn lse_steps_into_inline_branches_at_their_own_columns() {
    for (condition, assignment, expected) in [("1 = 1", "X <- 2", "2"), ("1 = 2", "X <- 3", "3")] {
        let source =
            format!("10 SI {condition} ALORS X <- 2 SINON X <- 3\n20 AFFICHER X\n30 TERMINER");
        let column = source.find(assignment).unwrap() + 1;
        let program = start(source, Language::Lse, None, None, true);
        let mut output = String::new();
        let mut steps = Vec::new();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    steps.push((snapshot.line, snapshot.column));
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
        assert!(steps.contains(&(1, column)), "{steps:?}");
        assert_eq!(output.trim(), expected);
    }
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

#[test]
fn lse_large_tables_show_both_ends_without_changing_output() {
    let source = "10 TABLEAU T[1000]
20 T[1] <- 7
30 T[1000] <- 9
40 AFFICHER T[1], T[1000]";
    let mut outputs = Vec::new();
    for debugging in [false, true] {
        let program = start(source.to_owned(), Language::Lse, None, None, debugging);
        let mut output = String::new();
        let mut saw_table = false;
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    if snapshot.line == 4 {
                        assert!(snapshot.variables.len() <= 128);
                        assert!(
                            snapshot
                                .variables
                                .iter()
                                .any(|(n, v)| n == "T[1]" && v == "7")
                        );
                        assert!(
                            snapshot
                                .variables
                                .iter()
                                .any(|(n, v)| n == "T[1000]" && v == "9")
                        );
                        saw_table = true;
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
        assert_eq!(saw_table, debugging);
        outputs.push(output);
    }
    assert_eq!(outputs[0], outputs[1]);
    assert!(outputs[0].contains('7') && outputs[0].contains('9'));
}

#[test]
fn lse_stop_at_a_step_does_not_execute_the_pending_statement() {
    let program = start(
        "10 X <- 1
20 AFFICHER X"
            .to_owned(),
        Language::Lse,
        None,
        None,
        true,
    );
    assert!(matches!(
        program.events.recv_timeout(Duration::from_secs(5)).unwrap(),
        ExecutionEvent::Debugger(_)
    ));
    program.control.send(ControlAction::Stop).unwrap();
    match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
        ExecutionEvent::Finished { stopped, .. } => assert!(stopped),
        event => panic!("evento inesperado: {event:?}"),
    }
}

#[test]
fn lse_samples_multidimensional_tables_in_row_major_order() {
    assert_eq!(
        super::runtime::sample_indices(&[2, 3], 4),
        [vec![1, 1], vec![1, 2], vec![2, 2], vec![2, 3]]
    );
    assert!(super::runtime::sample_indices(&[usize::MAX, 2], 10).is_empty());
    assert!(super::runtime::sample_indices(&[0, 2], 10).is_empty());
}

#[cfg(test)]
mod external_tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use crate::features::execution::{ControlAction, ExecutionEvent, start};
    use crate::languages::model::Language;

    const FACT_SOURCE: &str = "* Factorial\n\n100 PROCEDURE &FACT(N) LOCAL N\n110 SI N = 0 ALORS RESULTAT 1 SINON RESULTAT N * &FACT(N - 1)\n120 RETOUR\n";

    struct Project(PathBuf);

    impl Project {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "potoo-lse-external-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            fs::write(path.join("fact.lse"), FACT_SOURCE).unwrap();
            Self(path)
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn external_recursion_preserves_source_lines_and_output() {
        let project = Project::new();
        let source = "10 X <- &FACT(4)\n20 AFFICHER X\n30 TERMINER";
        let mut outputs = Vec::new();
        for debugging in [false, true] {
            let program = start(
                source.to_owned(),
                Language::Lse,
                None,
                Some(project.0.clone()),
                debugging,
            );
            let mut output = String::new();
            let mut external_columns = Vec::new();
            loop {
                match program
                    .events
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap()
                {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Debugger(snapshot) => {
                        if let Some(source) = snapshot.source {
                            assert_eq!(
                                source.path,
                                fs::canonicalize(project.0.join("fact.lse")).unwrap()
                            );
                            assert_eq!(snapshot.line, 4);
                            assert_eq!(source.text.as_ref(), FACT_SOURCE.trim_end_matches('\n'));
                            external_columns.push(snapshot.column);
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
                let line = FACT_SOURCE.lines().nth(3).unwrap();
                assert_eq!(external_columns.len(), 10);
                for (statement, expected) in [("SI N = 0", 5), ("RESULTAT 1", 1), ("RESULTAT N", 4)]
                {
                    let column = line.find(statement).unwrap() + 1;
                    assert_eq!(
                        external_columns.iter().filter(|&&c| c == column).count(),
                        expected
                    );
                }
            } else {
                assert!(external_columns.is_empty());
            }
            outputs.push(output);
        }
        assert_eq!(outputs[0], outputs[1]);
        assert_eq!(outputs[0].trim(), "24");
    }

    #[test]
    fn stop_in_external_procedure() {
        let project = Project::new();
        let program = start(
            "10 X <- &FACT(4)\n20 AFFICHER X".to_owned(),
            Language::Lse,
            None,
            Some(project.0.clone()),
            true,
        );
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) if snapshot.source.is_some() => {
                    program.control.send(ControlAction::Stop).unwrap();
                }
                ExecutionEvent::Debugger(_) => program.control.send(ControlAction::Step).unwrap(),
                ExecutionEvent::Finished { result, stopped } => {
                    assert!(result.is_ok());
                    assert!(stopped);
                    break;
                }
                event => panic!("evento inesperado: {event:?}"),
            }
        }
    }
}
