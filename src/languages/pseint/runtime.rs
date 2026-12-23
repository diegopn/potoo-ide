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
        let variables = step.variables().into_iter().map(|(name, variable)| {
            let value = variable.value.unwrap_or_else(|| {
                if variable.dimensions.is_empty() {
                    "—".to_owned()
                } else {
                    let dimensions = variable
                        .dimensions
                        .iter()
                        .map(|upper| format!("1..{upper}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("Array[{dimensions}]")
                }
            });
            (name, value)
        });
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

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    if let Err(diagnostic) = pseint::check(source) {
        return Err(vec![ExecutionDiagnostic {
            kind: crate::features::execution::DiagnosticKind::Syntax,
            message: diagnostic.message,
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
            message: diagnostic.message,
            location: Some((diagnostic.line, diagnostic.column)),
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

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
