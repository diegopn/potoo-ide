use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::features::execution::{
    ControlAction, DebugPauseReason, ExecutionDiagnostic, ExecutionEvent, InputPrompt,
    STOP_SENTINEL, WorkerIo,
};
use potoo_pseint_interpreter as pseint;

struct PseintHost<'a> {
    io: Rc<RefCell<&'a mut WorkerIo>>,
    next_pause_reason: Option<DebugPauseReason>,
}

struct WorkerWriter<'a> {
    io: Rc<RefCell<&'a mut WorkerIo>>,
}

impl Write for WorkerWriter<'_> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(buffer);
        self.io.borrow_mut().write_limited(&text);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.io.borrow_mut().flush_output();
        Ok(())
    }
}

impl pseint::Host for PseintHost<'_> {
    fn clear_screen(&mut self, output: &mut dyn Write) -> io::Result<()> {
        output.flush()?;
        let _ = self.io.borrow().events.send(ExecutionEvent::ClearOutput);
        Ok(())
    }

    fn read_line(
        &mut self,
        _input: &mut dyn io::BufRead,
        output: &mut dyn Write,
        line: &mut String,
    ) -> io::Result<usize> {
        output.flush()?;
        let input = self
            .io
            .borrow_mut()
            .send_input_prompt(InputPrompt {
                variable_name: None,
                data_type: None,
                immediate_character: false,
            })
            .map_err(io::Error::other)?;
        let input = input.trim_end_matches(['\r', '\n']);
        line.push_str(input);
        line.push('\n');
        Ok(input.len() + 1)
    }

    fn wait_for_key(&mut self, _input: &mut dyn io::BufRead) -> io::Result<()> {
        self.io
            .borrow_mut()
            .send_input_prompt(InputPrompt {
                variable_name: None,
                data_type: None,
                immediate_character: true,
            })
            .map(|_| ())
            .map_err(io::Error::other)
    }

    fn wait(&mut self, duration: Duration) -> io::Result<()> {
        let started = Instant::now();
        while started.elapsed() < duration {
            let mut io = self.io.borrow_mut();
            if io.poll_stop() {
                io.stopped = true;
                return Err(io::Error::other(STOP_SENTINEL));
            }
            drop(io);
            std::thread::sleep(
                duration
                    .saturating_sub(started.elapsed())
                    .min(Duration::from_millis(40)),
            );
        }
        Ok(())
    }

    fn on_line(&mut self, step: &pseint::Step<'_>) -> io::Result<()> {
        let mut io = self.io.borrow_mut();
        if io.poll_stop() {
            io.stopped = true;
            return Err(io::Error::other(STOP_SENTINEL));
        }
        if !io.debugging {
            return Ok(());
        }

        let pause_reason = self
            .next_pause_reason
            .take()
            .unwrap_or(DebugPauseReason::Debug);
        let variables = snapshot_variables(step);
        let action = io
            .await_action(WorkerIo::execution_snapshot(
                step.line,
                step.column,
                variables,
                Some(pause_reason),
            ))
            .map_err(io::Error::other)?;
        match action {
            ControlAction::Continue => io.debugging = false,
            ControlAction::Step => self.next_pause_reason = Some(DebugPauseReason::Step),
            ControlAction::Stop => {
                io.stopped = true;
                return Err(io::Error::other(STOP_SENTINEL));
            }
        }
        Ok(())
    }
}

// Step only exposes indexed reads during the callback. Bound both the number
// of reads and the number of dimensions so large arrays cannot stall a pause.
const MAX_ARRAY_PREVIEW_ELEMENTS: usize = 16;
const MAX_SNAPSHOT_ARRAY_ELEMENTS: usize = 64;
const MAX_PREVIEW_DIMENSIONS: usize = 8;

fn snapshot_variables(step: &pseint::Step<'_>) -> Vec<(String, String)> {
    let mut variables = Vec::new();
    let mut remaining = MAX_SNAPSHOT_ARRAY_ELEMENTS;
    let visible = step.variables();
    let mut arrays_left = visible
        .iter()
        .filter(|(_, variable)| !variable.dimensions.is_empty())
        .count();
    for (name, variable) in visible {
        if variable.dimensions.is_empty() {
            variables.push((name, variable.value.unwrap_or_else(|| "—".to_owned())));
            continue;
        }
        let dimensions = variable
            .dimensions
            .iter()
            .map(|upper| format!("1..{upper}"))
            .collect::<Vec<_>>()
            .join(", ");
        let limit = MAX_ARRAY_PREVIEW_ELEMENTS.min(remaining.div_ceil(arrays_left));
        arrays_left -= 1;
        let size = variable
            .dimensions
            .iter()
            .try_fold(1_usize, |size, &upper| {
                usize::try_from(upper)
                    .ok()
                    .filter(|&n| n > 0)
                    .map(|n| size.saturating_mul(n))
            });
        let truncated = size.is_some_and(|size| size > limit);
        variables.push((
            name.clone(),
            format!("Array[{dimensions}]{}", if truncated { " …" } else { "" }),
        ));
        if variable.dimensions.len() > MAX_PREVIEW_DIMENSIONS
            || variable.dimensions.iter().any(|upper| *upper < 1)
        {
            continue;
        }
        for indices in preview_indices(&variable.dimensions, limit) {
            let Some(element) = step.variable(&name, Some(&indices)) else {
                continue;
            };
            let subscript = indices
                .iter()
                .map(i32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            variables.push((
                format!("{name}[{subscript}]"),
                element.value.unwrap_or_else(|| "—".to_owned()),
            ));
            remaining -= 1;
        }
    }
    variables
}

// Sample both ends without traversing the intervening elements.
fn preview_indices(dimensions: &[i32], limit: usize) -> Vec<Vec<i32>> {
    if dimensions.is_empty()
        || dimensions.len() > MAX_PREVIEW_DIMENSIONS
        || dimensions.iter().any(|&upper| upper < 1)
        || limit == 0
    {
        return Vec::new();
    }
    let size = dimensions
        .iter()
        .fold(1_usize, |n, &upper| n.saturating_mul(upper as usize));
    let count = size.min(limit);
    let front = if size > limit {
        count - count / 4
    } else {
        count
    };
    let mut indices = vec![1; dimensions.len()];
    let mut result = Vec::with_capacity(count);
    for _ in 0..front {
        result.push(indices.clone());
        for (index, &upper) in indices.iter_mut().zip(dimensions).rev() {
            if *index < upper {
                *index += 1;
                break;
            }
            *index = 1;
        }
    }
    indices.copy_from_slice(dimensions);
    let mut tail = Vec::with_capacity(count - front);
    for _ in front..count {
        tail.push(indices.clone());
        for (index, &upper) in indices.iter_mut().zip(dimensions).rev() {
            if *index > 1 {
                *index -= 1;
                break;
            }
            *index = upper;
        }
    }
    result.extend(tail.into_iter().rev());
    result
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    if let Err(diagnostic) = pseint::check(source) {
        return Err(vec![ExecutionDiagnostic {
            kind: if super::diagnostics::is_type_error(&diagnostic.message) {
                crate::features::execution::DiagnosticKind::Type
            } else {
                crate::features::execution::DiagnosticKind::Syntax
            },
            message: super::diagnostics::message_with_backtrace(&diagnostic),
            location: Some((diagnostic.line, diagnostic.column)),
        }]);
    }

    let shared_io = Rc::new(RefCell::new(io));
    let mut host = PseintHost {
        io: shared_io.clone(),
        next_pause_reason: None,
    };
    let mut output = WorkerWriter {
        io: shared_io.clone(),
    };
    let mut input = io::Cursor::new([]);
    let result = pseint::run_with_host(source, &mut input, &mut output, &mut host);
    drop(output);
    drop(host);

    result.map_err(|diagnostic| {
        if diagnostic.message == STOP_SENTINEL {
            shared_io.borrow_mut().stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: crate::features::execution::DiagnosticKind::Runtime,
            message: super::diagnostics::message_with_backtrace(&diagnostic),
            location: Some((diagnostic.line, diagnostic.column)),
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn worker_run(
        source: &str,
        inputs: &[&str],
        debugging: bool,
        stop_on_input: bool,
    ) -> (
        String,
        Vec<crate::features::execution::DebuggerSnapshot>,
        Result<(), Vec<ExecutionDiagnostic>>,
        bool,
    ) {
        worker_run_with_action(
            source,
            inputs,
            debugging,
            stop_on_input,
            ControlAction::Step,
        )
    }

    fn worker_run_with_action(
        source: &str,
        inputs: &[&str],
        debugging: bool,
        stop_on_input: bool,
        action: ControlAction,
    ) -> (
        String,
        Vec<crate::features::execution::DebuggerSnapshot>,
        Result<(), Vec<ExecutionDiagnostic>>,
        bool,
    ) {
        let (events, receiver) = mpsc::sync_channel(64);
        let (input, input_receiver) = mpsc::channel();
        let (control, control_receiver) = mpsc::channel();
        let source = source.to_owned();
        let worker = std::thread::spawn(move || {
            let mut io = WorkerIo {
                events,
                input: input_receiver,
                control: control_receiver,
                pending_action: None,
                debugging,
                project_root: None,
                document_path: None,
                robot_world: crate::features::robot::RobotWorld::default(),
                cancellable: gtk::gio::Cancellable::new(),
                output_bytes: 0,
                output_pending: String::new(),
                output_truncated: false,
                stopped: false,
            };
            let result = execute(&source, &mut io);
            io.flush_output();
            (result, io.stopped)
        });
        let mut inputs = inputs.iter();
        let mut output = String::new();
        let mut snapshots = Vec::new();
        loop {
            match receiver.recv_timeout(Duration::from_secs(5)) {
                Ok(ExecutionEvent::Output(text)) => output.push_str(&text),
                Ok(ExecutionEvent::InputRequested(_)) if stop_on_input => {
                    control.send(ControlAction::Stop).unwrap();
                }
                Ok(ExecutionEvent::InputRequested(_)) => {
                    input
                        .send(inputs.next().expect("unexpected input request").to_string())
                        .unwrap();
                }
                Ok(ExecutionEvent::Debugger(snapshot)) => {
                    snapshots.push(snapshot);
                    control.send(action).unwrap();
                }
                Ok(_) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("PSeInt worker did not respond"),
            }
        }
        let (result, stopped) = worker.join().unwrap();
        (output, snapshots, result, stopped)
    }

    #[test]
    fn debug_and_normal_sample_have_identical_output_and_errors() {
        let (normal, _, normal_result, _) = worker_run(
            super::super::examples::SAMPLE,
            &["8", "11", "6", "-1"],
            false,
            false,
        );
        let (debug, snapshots, debug_result, _) = worker_run(
            super::super::examples::SAMPLE,
            &["8", "11", "6", "-1"],
            true,
            false,
        );
        assert_eq!(normal_result, Ok(()));
        assert_eq!(debug_result, normal_result);
        assert_eq!(debug, normal);
        assert!(!snapshots.is_empty());

        let invalid = "Algoritmo Error\nSi Verdadero Entonces\nFinAlgoritmo";
        let (_, _, normal_result, _) = worker_run(invalid, &[], false, false);
        let (_, snapshots, debug_result, _) = worker_run(invalid, &[], true, false);
        assert!(normal_result.is_err());
        assert_eq!(normal_result, debug_result);
        assert!(snapshots.is_empty());
    }

    #[test]
    fn debug_previews_arrays_and_keeps_scopes_and_sessions_separate() {
        let source = "SubProceso Cambiar(x Por Valor)\nx <- 9\nEscribir x\nFinSubProceso\nAlgoritmo Datos\nDimension a[2], m[2,3], grande[100]\na[1] <- 4\nm[2,3] <- 7\nx <- 2\nCambiar(x)\nEscribir x\nFinAlgoritmo";
        for _ in 0..2 {
            let (output, snapshots, result, _) = worker_run(source, &[], true, false);
            assert_eq!(result, Ok(()));
            assert_eq!(output, "9\n2\n");
            assert!(
                snapshots
                    .iter()
                    .any(|s| s.variables.iter().any(|(n, v)| n == "A[1]" && v == "4"))
            );
            assert!(
                snapshots
                    .iter()
                    .any(|s| s.variables.iter().any(|(n, v)| n == "M[2, 3]" && v == "7"))
            );
            assert!(
                snapshots
                    .iter()
                    .any(|s| s.variables.iter().any(|(n, v)| n == "A[2]" && v == "—"))
            );
            assert!(snapshots.iter().all(|s| {
                s.variables
                    .iter()
                    .filter(|(n, _)| n.starts_with("GRANDE["))
                    .count()
                    <= MAX_ARRAY_PREVIEW_ELEMENTS
            }));
            assert!(
                snapshots
                    .iter()
                    .any(|s| s.line == 3 && s.variables.iter().any(|(n, v)| n == "X" && v == "9"))
            );
            assert!(
                snapshots
                    .iter()
                    .any(|s| s.line == 11 && s.variables.iter().any(|(n, v)| n == "X" && v == "2"))
            );
        }
    }

    #[test]
    fn large_array_previews_include_both_ends_in_row_major_order() {
        assert_eq!(
            preview_indices(&[2, 10], 4),
            [vec![1, 1], vec![1, 2], vec![1, 3], vec![2, 10]]
        );
        assert_eq!(preview_indices(&[2, 2], 16).len(), 4);
        assert!(preview_indices(&[0], 16).is_empty());
        assert!(preview_indices(&[1; 9], 16).is_empty());
        assert_eq!(
            preview_indices(&[i32::MAX, i32::MAX], 16).last(),
            Some(&vec![i32::MAX, i32::MAX])
        );
        let source =
            "Algoritmo Dados\nDimension a[100]\na[100] <- 42\nEscribir a[100]\nFinAlgoritmo";
        let (output, snapshots, result, _) = worker_run(source, &[], true, false);
        assert_eq!(result, Ok(()));
        assert_eq!(output, "42\n");
        assert!(snapshots.iter().any(|snapshot| {
            snapshot
                .variables
                .iter()
                .any(|(name, value)| name == "A[100]" && value == "42")
                && snapshot
                    .variables
                    .iter()
                    .any(|(name, value)| name == "A" && value.ends_with('…'))
        }));
    }

    #[test]
    fn stopping_during_read_and_wait_ends_execution() {
        let source = "Algoritmo Entrada\nLeer dato\nEscribir dato\nFinAlgoritmo";
        let (_, _, result, stopped) = worker_run(source, &[], false, true);
        assert!(result.is_err() && stopped);
        let (events, _receiver) = mpsc::sync_channel(32);
        let (_, input) = mpsc::channel();
        let (control, control_receiver) = mpsc::channel();
        control.send(ControlAction::Stop).unwrap();
        let mut io = WorkerIo {
            events,
            input,
            control: control_receiver,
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
        };
        let shared = Rc::new(RefCell::new(&mut io));
        let mut host = PseintHost {
            io: shared.clone(),
            next_pause_reason: None,
        };
        assert_eq!(
            pseint::Host::wait(&mut host, Duration::from_secs(1))
                .unwrap_err()
                .to_string(),
            STOP_SENTINEL
        );
        drop(host);
        drop(shared);
        assert!(io.stopped);
    }

    #[test]
    fn continue_and_stop_at_debug_pause() {
        let source = "Algoritmo Demo\nx <- 1\nx <- x + 1\nEscribir x\nFinAlgoritmo";
        let (output, snapshots, result, stopped) =
            worker_run_with_action(source, &[], true, false, ControlAction::Continue);
        assert_eq!(output, "2\n");
        assert_eq!(result, Ok(()));
        assert_eq!(snapshots.len(), 1);
        assert!(!stopped);
        let (output, snapshots, result, stopped) =
            worker_run_with_action(source, &[], true, false, ControlAction::Stop);
        assert!(output.is_empty());
        assert_eq!(snapshots.len(), 1);
        assert!(result.is_err() && stopped);
    }

    #[test]
    fn api_indices_and_recursive_frames_are_scoped_to_the_callback() {
        #[derive(Default)]
        struct Inspector {
            depths: Vec<usize>,
            saw_return: bool,
            checked_indices: bool,
        }
        impl pseint::Host for Inspector {
            fn on_line(&mut self, step: &pseint::Step<'_>) -> io::Result<()> {
                if step.routine == "FACTORIAL" {
                    self.depths.push(step.call_depth);
                } else if step.line == 11 && step.call_depth == 0 {
                    self.saw_return = true;
                    assert_eq!(
                        step.variable("resultado", None).and_then(|v| v.value),
                        Some("6".into())
                    );
                }
                if step.line == 11 {
                    assert!(step.variable("datos", Some(&[0])).is_none());
                    assert!(step.variable("datos", Some(&[3])).is_none());
                    assert!(step.variable("datos", Some(&[1, 1])).is_none());
                    assert!(step.variable("inexistente", None).is_none());
                    assert!(step.variable("datos", Some(&[1])).unwrap().value.is_none());
                    self.checked_indices = true;
                }
                Ok(())
            }
        }
        let source = "Funcion salida <- Factorial(n)\nSi n <= 1 Entonces\nsalida <- 1\nSino\nsalida <- n * Factorial(n - 1)\nFinSi\nFinFuncion\nAlgoritmo Demo\nDimension datos[2]\nresultado <- Factorial(3)\nEscribir resultado\nFinAlgoritmo";
        let mut inspector = Inspector::default();
        let mut output = Vec::new();
        pseint::run_with_host(
            source,
            &mut io::Cursor::new([]),
            &mut output,
            &mut inspector,
        )
        .unwrap();
        assert_eq!(output, b"6\n");
        assert!(inspector.depths.contains(&1) && inspector.depths.contains(&3));
        assert!(inspector.saw_return && inspector.checked_indices);
    }

    #[test]
    fn stopping_a_loop_reaches_the_host() {
        let (events, _receiver) = mpsc::sync_channel(32);
        let (_, input) = mpsc::channel();
        let (control, control_receiver) = mpsc::channel();
        control.send(ControlAction::Stop).unwrap();
        let mut io = WorkerIo {
            events,
            input,
            control: control_receiver,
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
        };
        let source = "Algoritmo Bucle\nMientras Verdadero Hacer\nFinMientras\nFinAlgoritmo";
        let errors = execute(source, &mut io).unwrap_err();
        assert!(io.stopped);
        assert_eq!(errors[0].message, STOP_SENTINEL);
    }
}
