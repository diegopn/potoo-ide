//! Run the interpreter in a child process so cancellation also interrupts
//! computation that never calls the host.
use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, InputPrompt,
    STOP_SENTINEL, WorkerIo,
};
use potoo_glossa_interpreter::{Host, RunError, Value};

const MAGIC: &[u8] = b"PGW1";
const MAX_FRAME: usize = 64 * 1024 * 1024;

fn send_frame(stream: &mut impl Write, tag: u8, data: &str) -> io::Result<()> {
    let length = u32::try_from(data.len()).map_err(io::Error::other)?;
    if data.len() > MAX_FRAME {
        return Err(io::Error::other("mensagem de execução muito grande"));
    }
    stream.write_all(MAGIC)?;
    stream.write_all(&[tag])?;
    stream.write_all(&length.to_le_bytes())?;
    stream.write_all(data.as_bytes())?;
    stream.flush()
}

fn receive_frame(stream: &mut impl Read) -> io::Result<(u8, String)> {
    let mut matched = 0;
    while matched < MAGIC.len() {
        let mut byte = [0];
        stream.read_exact(&mut byte)?;
        if byte[0] == MAGIC[matched] {
            matched += 1;
        } else {
            matched = usize::from(byte[0] == MAGIC[0]);
        }
    }
    let mut header = [0; 5];
    stream.read_exact(&mut header)?;
    let length = u32::from_le_bytes(header[1..].try_into().unwrap()) as usize;
    if length > MAX_FRAME {
        return Err(io::Error::other("mensagem de execução muito grande"));
    }
    let mut data = vec![0; length];
    stream.read_exact(&mut data)?;
    let data = String::from_utf8(data).map_err(io::Error::other)?;
    Ok((header[0], data))
}

struct ChildHost<R, W> {
    input: R,
    output: W,
    debug_enabled: bool,
}

impl<R: Read, W: Write> Host for ChildHost<R, W> {
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
        let mut values = Vec::new();
        for _ in 0..count {
            send_frame(&mut self.output, b'I', "")?;
            let (tag, value) = receive_frame(&mut self.input)?;
            if tag != b'V' {
                return Err(io::Error::other("resposta de entrada inválida"));
            }
            values.push(value.trim_end_matches(['\r', '\n']).to_owned());
        }
        Ok(values)
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        let line = values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        send_frame(&mut self.output, b'O', &format!("{line}\n"))
    }
}

fn encode_snapshot(span: super::debug_vm::Span, variables: Vec<(String, String)>) -> String {
    let mut data = format!("{}:{}:", span.line, span.column);
    for (name, value) in variables {
        data.push_str(&format!("{}:{name}{}:{value}", name.len(), value.len()));
    }
    data
}

fn decode_snapshot(mut data: &str) -> Option<(usize, usize, Vec<(String, String)>)> {
    fn number(data: &mut &str) -> Option<usize> {
        let (n, rest) = data.split_once(':')?;
        *data = rest;
        n.parse().ok()
    }
    fn field(data: &mut &str) -> Option<String> {
        let size = number(data)?;
        let value = data.get(..size)?.to_owned();
        *data = data.get(size..)?;
        Some(value)
    }
    let line = number(&mut data)?;
    let column = number(&mut data)?;
    let mut variables = Vec::new();
    while !data.is_empty() {
        variables.push((field(&mut data)?, field(&mut data)?));
    }
    Some((line, column, variables))
}

impl<R: Read, W: Write> super::debug_vm::Host for ChildHost<R, W> {
    fn wants_debug_step(&self) -> bool {
        self.debug_enabled
    }

    fn debug_step(
        &mut self,
        span: super::debug_vm::Span,
        variables: Vec<(String, String)>,
    ) -> io::Result<()> {
        send_frame(&mut self.output, b'B', &encode_snapshot(span, variables))?;
        let (tag, action) = receive_frame(&mut self.input)?;
        if tag != b'V' {
            return Err(io::Error::other("controle de depuração inválido"));
        }
        match action.as_str() {
            "S" => Ok(()),
            "C" => {
                self.debug_enabled = false;
                Ok(())
            }
            _ => Err(io::Error::other("controle de depuração inválido")),
        }
    }

    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
        Host::read_values(self, count)
    }

    fn write_values(&mut self, values: &[super::debug_vm::Value]) -> io::Result<()> {
        let line = values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        send_frame(&mut self.output, b'O', &format!("{line}\n"))
    }
}

fn run_debug(
    source: &str,
    host: &mut impl super::debug_vm::Host,
) -> Result<(), Vec<ExecutionDiagnostic>> {
    use super::debug_vm::{Diagnostic, RunError};
    fn diagnostic(d: Diagnostic) -> ExecutionDiagnostic {
        ExecutionDiagnostic {
            kind: if d.message.starts_with("unexpected character")
                || d.message == "unterminated character literal"
            {
                DiagnosticKind::Lexical
            } else {
                DiagnosticKind::Syntax
            },
            message: d.message,
            location: Some((d.span.line, d.span.column)),
        }
    }
    super::debug_vm::run(source, host).map_err(|error| match error {
        RunError::Parse(errors) => errors.into_iter().map(diagnostic).collect(),
        RunError::Runtime(error) => vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            location: Some((error.span.line, error.span.column)),
        }],
        RunError::Host(error) => vec![runtime_error(error.to_string())],
    })
}

fn parse_diagnostic(diagnostic: potoo_glossa_interpreter::Diagnostic) -> ExecutionDiagnostic {
    ExecutionDiagnostic {
        kind: if diagnostic.message.starts_with("unexpected character")
            || diagnostic.message == "unterminated character literal"
        {
            DiagnosticKind::Lexical
        } else {
            DiagnosticKind::Syntax
        },
        message: diagnostic.message,
        location: Some((diagnostic.span.line, diagnostic.span.column)),
    }
}

fn run(source: &str, host: &mut impl Host) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = potoo_glossa_interpreter::parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(parse_diagnostic)
            .collect::<Vec<_>>()
    })?;
    potoo_glossa_interpreter::execute(&program, host).map_err(|error| match error {
        RunError::Parse(diagnostics) => diagnostics.into_iter().map(parse_diagnostic).collect(),
        RunError::Runtime(error) => vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            location: Some((error.span.line, error.span.column)),
        }],
        RunError::Host(error) => vec![runtime_error(error.to_string())],
    })
}

fn runtime_error(message: String) -> ExecutionDiagnostic {
    ExecutionDiagnostic {
        kind: DiagnosticKind::Runtime,
        message,
        location: None,
    }
}

fn worker_protocol(input: impl Read, output: impl Write) -> io::Result<()> {
    let mut host = ChildHost {
        input,
        output,
        debug_enabled: false,
    };
    let (tag, source) = receive_frame(&mut host.input)?;
    if tag != b'S' && tag != b'G' {
        return Err(io::Error::other("código fonte inválido"));
    }
    host.debug_enabled = tag == b'G';
    let result = if host.debug_enabled {
        run_debug(&source, &mut host)
    } else {
        run(&source, &mut host)
    };
    match result {
        Ok(()) => send_frame(&mut host.output, b'F', ""),
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                let kind = match diagnostic.kind {
                    DiagnosticKind::Lexical => 0,
                    DiagnosticKind::Syntax => 1,
                    DiagnosticKind::Type => 2,
                    DiagnosticKind::Runtime => 3,
                };
                let (line, column) = diagnostic.location.unwrap_or((0, 0));
                let data = format!("{kind}\t{line}\t{column}\t{}", diagnostic.message);
                send_frame(&mut host.output, b'D', &data)?;
            }
            send_frame(&mut host.output, b'F', "")
        }
    }
}

pub(crate) fn worker_main() {
    let _ = worker_protocol(io::stdin().lock(), io::stdout().lock());
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn decode_diagnostic(data: &str) -> Option<ExecutionDiagnostic> {
    let mut fields = data.splitn(4, '\t');
    let kind = match fields.next()? {
        "0" => DiagnosticKind::Lexical,
        "1" => DiagnosticKind::Syntax,
        "2" => DiagnosticKind::Type,
        "3" => DiagnosticKind::Runtime,
        _ => return None,
    };
    let line: usize = fields.next()?.parse().ok()?;
    let column: usize = fields.next()?.parse().ok()?;
    Some(ExecutionDiagnostic {
        kind,
        location: (line > 0 && column > 0).then_some((line, column)),
        message: fields.next()?.to_owned(),
    })
}

fn execute_with_command(
    source: &str,
    io: &mut WorkerIo,
    mut command: Command,
) -> Result<(), Vec<ExecutionDiagnostic>> {
    let failure = |message: String| vec![runtime_error(message)];
    if io.poll_stop() {
        io.stopped = true;
        return Err(failure(STOP_SENTINEL.to_owned()));
    }
    let child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| failure(error.to_string()))?;
    let mut child = ChildGuard(child);
    let mut input = child.0.stdin.take().unwrap();
    let mut output = child.0.stdout.take().unwrap();
    // Pipe writes may block for large source files or input values. Keep them
    // off the cancellation thread too. Killing the child closes the pipe.
    let (write_sender, write_receiver) = mpsc::channel::<(u8, String)>();
    std::thread::spawn(move || {
        for (tag, data) in write_receiver {
            if send_frame(&mut input, tag, &data).is_err() {
                break;
            }
        }
    });
    write_sender
        .send((if io.debugging { b'G' } else { b'S' }, source.to_owned()))
        .map_err(|error| failure(error.to_string()))?;

    // Keep blocking pipe reads off the cancellation thread. A bounded channel
    // applies backpressure when the program produces output rapidly.
    let (sender, receiver) = mpsc::sync_channel(16);
    std::thread::spawn(move || {
        loop {
            let frame = receive_frame(&mut output);
            let failed = frame.is_err();
            if sender.send(frame).is_err() || failed {
                break;
            }
        }
    });
    let mut diagnostics = Vec::new();
    let mut stepped = false;
    loop {
        if io.poll_stop() {
            io.stopped = true;
            return Err(failure(STOP_SENTINEL.to_owned()));
        }
        let (tag, data) = match receiver.recv_timeout(Duration::from_millis(20)) {
            Ok(Ok(frame)) => frame,
            Ok(Err(error)) => return Err(failure(error.to_string())),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(failure("execução interrompida".to_owned()));
            }
        };
        match tag {
            b'O' => {
                io.write_limited(&data);
            }
            b'I' => {
                let value = io
                    .send_input_prompt(InputPrompt {
                        variable_name: None,
                        data_type: None,
                        immediate_character: false,
                    })
                    .map_err(failure)?;
                write_sender
                    .send((b'V', value))
                    .map_err(|error| failure(error.to_string()))?;
            }
            b'B' => {
                let (line, column, variables) = decode_snapshot(&data)
                    .ok_or_else(|| failure("estado de depuração inválido".to_owned()))?;
                let reason = if stepped {
                    DebugPauseReason::Step
                } else {
                    DebugPauseReason::Debug
                };
                let snapshot = WorkerIo::execution_snapshot(line, column, variables, Some(reason));
                let action = io.await_action(snapshot).map_err(failure)?;
                match action {
                    ControlAction::Stop => {
                        io.stopped = true;
                        return Err(failure(STOP_SENTINEL.to_owned()));
                    }
                    ControlAction::Continue => {
                        io.debugging = false;
                        write_sender
                            .send((b'V', "C".to_owned()))
                            .map_err(|error| failure(error.to_string()))?;
                    }
                    ControlAction::Step => {
                        stepped = true;
                        write_sender
                            .send((b'V', "S".to_owned()))
                            .map_err(|error| failure(error.to_string()))?;
                    }
                }
            }
            b'D' => diagnostics.push(
                decode_diagnostic(&data)
                    .ok_or_else(|| failure("diagnóstico inválido".to_owned()))?,
            ),
            b'F' => {
                return if diagnostics.is_empty() {
                    Ok(())
                } else {
                    Err(diagnostics)
                };
            }
            _ => return Err(failure("mensagem de execução inválida".to_owned())),
        }
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let executable =
        std::env::current_exe().map_err(|error| vec![runtime_error(error.to_string())])?;
    let mut command = Command::new(executable);
    #[cfg(not(test))]
    command.arg("--glossa-worker");
    #[cfg(test)]
    command
        .args([
            "--exact",
            "languages::glossa::runtime::tests::child_entry",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("POTO0_GLOSSA_TEST_CHILD", "1");
    execute_with_command(source, io, command)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::execution::{ControlAction, ExecutionEvent, start};
    use crate::languages::model::Language;

    #[test]
    fn child_entry() {
        if std::env::var_os("POTO0_GLOSSA_TEST_CHILD").is_some() {
            worker_main();
        }
    }

    #[test]
    fn continuous_computation_can_be_stopped() {
        let source = format!(
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nx <- 0\nΓΡΑΨΕ '{}'\nΟΣΟ 1 = 1 ΕΠΑΝΑΛΑΒΕ\nx <- x + 1\nΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ",
            "a".repeat(4096)
        );
        let program = start(source, Language::Glossa, None, None, false);
        assert!(matches!(
            program.events.recv_timeout(Duration::from_secs(5)).unwrap(),
            ExecutionEvent::Output(_)
        ));
        std::thread::sleep(Duration::from_millis(30));
        program.control.send(ControlAction::Stop).unwrap();
        loop {
            match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::Finished { stopped, .. } => {
                    assert!(stopped);
                    break;
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod debug_tests {
    use super::super::debug_vm;
    use super::*;
    use crate::languages::model::Language;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Capture {
        input: VecDeque<String>,
        output: Vec<String>,
        steps: Vec<(usize, Vec<(String, String)>)>,
    }

    impl Host for Capture {
        fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
            (0..count)
                .map(|_| {
                    self.input
                        .pop_front()
                        .ok_or_else(|| io::Error::other("missing input"))
                })
                .collect()
        }

        fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
            self.output.push(
                values
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            Ok(())
        }
    }

    impl debug_vm::Host for Capture {
        fn wants_debug_step(&self) -> bool {
            true
        }

        fn debug_step(
            &mut self,
            span: debug_vm::Span,
            variables: Vec<(String, String)>,
        ) -> io::Result<()> {
            self.steps.push((span.line, variables));
            Ok(())
        }

        fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
            Host::read_values(self, count)
        }

        fn write_values(&mut self, values: &[debug_vm::Value]) -> io::Result<()> {
            self.output.push(
                values
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            Ok(())
        }
    }

    const PROGRAM: &str = r#"ΠΡΟΓΡΑΜΜΑ Test
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: a[3], i, total
ΑΡΧΗ
ΔΙΑΒΑΣΕ total
ΓΙΑ i ΑΠΟ 1 ΜΕΧΡΙ 3 ΕΠΑΝΑΛΑΒΕ
  a[i] <- fact(i)
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΚΑΛΕΣΕ add(a, total)
ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ
  total <- total + 1
ΜΕΧΡΙΣ_ΟΤΟΥ total >= 12
ΟΣΟ total < 14 ΕΠΑΝΑΛΑΒΕ
  total <- total + 1
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΕΠΙΛΕΞΕ total
ΠΕΡΙΠΤΩΣΗ ΑΠΟ 13 ΜΕΧΡΙ 15
  ΓΡΑΨΕ total, a[3]
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  ΓΡΑΨΕ 0
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΣΥΝΑΡΤΗΣΗ fact(n): ΑΚΕΡΑΙΑ
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: n
ΑΡΧΗ
ΑΝ n <= 1 ΤΟΤΕ
  fact <- 1
ΑΛΛΙΩΣ
  fact <- n * fact(n - 1)
ΤΕΛΟΣ_ΑΝ
ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ
ΔΙΑΔΙΚΑΣΙΑ add(v, s)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: v[3], s, j
ΑΡΧΗ
ΓΙΑ j ΑΠΟ 1 ΜΕΧΡΙ 3 ΕΠΑΝΑΛΑΒΕ
  s <- s + v[j]
ΤΕΛΟΣ_ΕΠΑΝΑΛΗΨΗΣ
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"#;

    #[test]
    fn snapshot_protocol_preserves_unicode_and_delimiters() {
        let span = debug_vm::Span {
            line: 19,
            column: 7,
        };
        let variables = vec![
            ("τιμή:α".to_owned(), "κείμενο: 3\nΩ".to_owned()),
            ("πίνακας[1]".to_owned(), "".to_owned()),
        ];
        let encoded = encode_snapshot(span, variables.clone());
        assert_eq!(decode_snapshot(&encoded), Some((19, 7, variables)));
        for invalid in ["", "1:2:1:α", "1:2:99:x", "1:2:1:x", "x:2:"] {
            assert!(decode_snapshot(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn worker_step_then_continue_keeps_protocol_out_of_output() {
        let source = "ΠΡΟΓΡΑΜΜΑ Δοκιμή\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: τιμή\nΑΡΧΗ\nτιμή <- 1\nΓΡΑΨΕ τιμή\nΓΡΑΨΕ 'Ω:ναι'\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        let mut input = Vec::new();
        send_frame(&mut input, b'G', source).unwrap();
        send_frame(&mut input, b'V', "S").unwrap();
        send_frame(&mut input, b'V', "C").unwrap();
        let mut output = Vec::new();
        worker_protocol(io::Cursor::new(input), &mut output).unwrap();
        let mut output = io::Cursor::new(output);
        let (tag, data) = receive_frame(&mut output).unwrap();
        assert_eq!(tag, b'B');
        let (line, _, values) = decode_snapshot(&data).unwrap();
        assert_eq!(line, 5);
        assert!(values.contains(&("ΤΙΜΉ".to_owned(), "—".to_owned())));
        let (tag, data) = receive_frame(&mut output).unwrap();
        assert_eq!(tag, b'B');
        let (line, _, values) = decode_snapshot(&data).unwrap();
        assert_eq!(line, 6);
        assert!(values.contains(&("ΤΙΜΉ".to_owned(), "1".to_owned())));
        assert_eq!(
            receive_frame(&mut output).unwrap(),
            (b'O', "1\n".to_owned())
        );
        assert_eq!(
            receive_frame(&mut output).unwrap(),
            (b'O', "Ω:ναι\n".to_owned())
        );
        assert_eq!(receive_frame(&mut output).unwrap(), (b'F', String::new()));
        assert_eq!(output.position() as usize, output.get_ref().len());
    }

    #[test]
    fn shadowed_parameters_and_copy_back_match_normal_execution() {
        let source = r#"ΠΡΟΓΡΑΜΜΑ Δοκιμή
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: x
ΑΡΧΗ
x <- 7
ΚΑΛΕΣΕ outer(x)
ΓΡΑΨΕ x
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΔΙΑΔΙΚΑΣΙΑ outer(x)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: x
ΑΡΧΗ
x <- x + 1
ΚΑΛΕΣΕ inner(x)
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ
ΔΙΑΔΙΚΑΣΙΑ inner(x)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: x
ΑΡΧΗ
x <- x + 1
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"#;
        let mut regular = Capture::default();
        let mut debug = Capture::default();
        let normal = potoo_glossa_interpreter::run(source, &mut regular);
        let stepped = debug_vm::run(source, &mut debug);
        assert_eq!(
            normal.map_err(|e| e.to_string()),
            stepped.map_err(|e| e.to_string())
        );
        assert_eq!(regular.output, ["9"]);
        assert_eq!(regular.output, debug.output);
        assert!(debug.steps.iter().any(|(_, values)| {
            values.contains(&("main [0] / X".to_owned(), "7".to_owned()))
                && values.contains(&("OUTER [1] / X".to_owned(), "8".to_owned()))
                && values.contains(&("INNER [2] / X".to_owned(), "8".to_owned()))
        }));
    }

    #[test]
    fn debug_execution_matches_regular_execution_and_retains_frames() {
        for source in [PROGRAM, super::super::examples::SAMPLE] {
            let input = if source == PROGRAM {
                vec!["0".to_owned()]
            } else {
                vec!["2", "8", "12"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            };
            let mut regular = Capture {
                input: input.clone().into(),
                ..Default::default()
            };
            let mut debug = Capture {
                input: input.into(),
                ..Default::default()
            };
            let normal = potoo_glossa_interpreter::run(source, &mut regular);
            let stepped = debug_vm::run(source, &mut debug);
            assert_eq!(
                normal.map_err(|e| e.to_string()),
                stepped.map_err(|e| e.to_string())
            );
            assert_eq!(regular.output, debug.output);
            assert!(!debug.steps.is_empty());
            if source == PROGRAM {
                assert!(
                    debug.steps.iter().any(|(_, vars)| vars
                        .iter()
                        .any(|(name, _)| name.starts_with("FACT [1] / ")))
                );
                assert!(debug.steps.iter().filter(|(line, _)| *line == 6).count() >= 3);
                assert_eq!(debug.output, ["14 6"]);
            }
        }
    }

    #[test]
    fn selection_boundaries_and_expression_conventions_match_in_debug() {
        let source = r#"ΠΡΟΓΡΑΜΜΑ Συμβάσεις
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: x
ΑΡΧΗ
ΔΙΑΒΑΣΕ x
ΕΠΙΛΕΞΕ x
ΠΕΡΙΠΤΩΣΗ ΑΠΟ 2 ΜΕΧΡΙ 4
  ΓΡΑΨΕ 'first'
ΠΕΡΙΠΤΩΣΗ 5..7
  ΓΡΑΨΕ 'second'
ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ
  ΓΡΑΨΕ 'outside'
ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ
ΓΡΑΨΕ 2 ^ 3 ^ 2
ΓΡΑΨΕ ΗΜ(90), ΣΥΝ(0), ΕΦ(0), ΛΟΓ(1)
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
"#;
        for (input, expected) in [
            ("1", "outside"),
            ("2", "first"),
            ("4", "first"),
            ("5", "second"),
            ("7", "second"),
            ("8", "outside"),
        ] {
            let mut regular = Capture {
                input: [input.to_owned()].into(),
                ..Default::default()
            };
            let mut debug = Capture {
                input: [input.to_owned()].into(),
                ..Default::default()
            };
            potoo_glossa_interpreter::run(source, &mut regular).unwrap();
            debug_vm::run(source, &mut debug).unwrap();
            assert_eq!(regular.output, debug.output);
            assert!(!debug.steps.is_empty());
            assert_eq!(regular.output[0], expected);
            assert_eq!(regular.output[1], "64");
            let values: Vec<f64> = regular.output[2]
                .split_whitespace()
                .map(|value| value.parse().unwrap())
                .collect();
            assert!((values[0] - 90.0_f64.sin()).abs() < 1e-12);
            assert_eq!(&values[1..], &[1.0, 0.0, 0.0]);
        }
    }

    #[test]
    fn invalid_typed_input_matches_in_debug() {
        let source =
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΔΙΑΒΑΣΕ x\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        let mut regular = Capture {
            input: ["invalid".to_owned()].into(),
            ..Default::default()
        };
        let mut debug = Capture {
            input: ["invalid".to_owned()].into(),
            ..Default::default()
        };
        let normal = potoo_glossa_interpreter::run(source, &mut regular);
        let stepped = debug_vm::run(source, &mut debug);
        assert!(normal.is_err());
        assert_eq!(
            normal.map_err(|e| e.to_string()),
            stepped.map_err(|e| e.to_string())
        );
        assert_eq!(regular.output, debug.output);
    }

    #[test]
    fn snapshots_include_callers_when_debugging_is_enabled_inside_a_call() {
        struct LateDebug {
            enabled: bool,
            snapshots: Vec<Vec<(String, String)>>,
        }

        impl debug_vm::Host for LateDebug {
            fn wants_debug_step(&self) -> bool {
                self.enabled
            }

            fn debug_step(
                &mut self,
                _span: debug_vm::Span,
                variables: Vec<(String, String)>,
            ) -> io::Result<()> {
                self.snapshots.push(variables);
                Ok(())
            }

            fn read_values(&mut self, _count: usize) -> io::Result<Vec<String>> {
                Ok(Vec::new())
            }

            fn write_values(&mut self, _values: &[debug_vm::Value]) -> io::Result<()> {
                self.enabled = true;
                Ok(())
            }
        }

        let source = r#"ΠΡΟΓΡΑΜΜΑ P
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: x
ΑΡΧΗ
x <- 7
ΚΑΛΕΣΕ outer(x)
ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ
ΔΙΑΔΙΚΑΣΙΑ outer(y)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: y
ΑΡΧΗ
y <- y + 1
ΓΡΑΨΕ y
ΚΑΛΕΣΕ inner(y)
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ
ΔΙΑΔΙΚΑΣΙΑ inner(z)
ΜΕΤΑΒΛΗΤΕΣ
ΑΚΕΡΑΙΕΣ: z
ΑΡΧΗ
ΓΡΑΨΕ z
ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ"#;
        let mut host = LateDebug {
            enabled: false,
            snapshots: Vec::new(),
        };
        debug_vm::run(source, &mut host).expect("nested calls succeed");
        assert!(
            host.snapshots.iter().any(|variables| {
                variables
                    .iter()
                    .any(|(name, value)| name == "main [0] / X" && value == "7")
                    && variables
                        .iter()
                        .any(|(name, value)| name == "OUTER [1] / Y" && value == "8")
            }),
            "{:?}",
            host.snapshots
        );
    }

    #[test]
    fn debug_errors_match_regular_execution() {
        for statement in ["ΓΡΑΨΕ missing", "ΓΡΑΨΕ x", "x <- 1 DIV 0", "ΓΡΑΨΕ x[1]"] {
            let source = format!(
                "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\n{statement}\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"
            );
            let mut regular = Capture::default();
            let mut debug = Capture::default();
            assert_eq!(
                potoo_glossa_interpreter::run(&source, &mut regular).map_err(|e| e.to_string()),
                debug_vm::run(&source, &mut debug).map_err(|e| e.to_string())
            );
            assert_eq!(regular.output, debug.output);
        }
    }

    #[test]
    fn debugger_controls_step_continue_and_stop() {
        use crate::features::execution::{ExecutionEvent, start};
        for action in [ControlAction::Continue, ControlAction::Stop] {
            let program = start(PROGRAM.to_owned(), Language::Glossa, None, None, true);
            let mut pauses = 0;
            let mut output = String::new();
            loop {
                match program
                    .events
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap()
                {
                    ExecutionEvent::Debugger(snapshot) => {
                        pauses += 1;
                        assert_eq!(snapshot.line, 5);
                        program.control.send(action).unwrap();
                    }
                    ExecutionEvent::InputRequested(_) => {
                        program.input.send("0".to_owned()).unwrap()
                    }
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Finished { result, stopped } => {
                        assert!(result.is_ok());
                        assert_eq!(stopped, action == ControlAction::Stop);
                        break;
                    }
                    _ => {}
                }
            }
            assert_eq!(pauses, 1);
            if action == ControlAction::Continue {
                assert_eq!(output.trim(), "14 6");
            }
        }
    }

    #[test]
    fn debugger_steps_with_live_values() {
        use crate::features::execution::{ExecutionEvent, start};
        let source = "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nx <- 1\nx <- x + 1\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        let program = start(source.to_owned(), Language::Glossa, None, None, true);
        let mut snapshots = Vec::new();
        let mut output = String::new();
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) => {
                    snapshots.push(snapshot);
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { result, stopped } => {
                    assert!(result.is_ok());
                    assert!(!stopped);
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(
            snapshots.iter().map(|s| s.line).collect::<Vec<_>>(),
            [5, 6, 7]
        );
        assert!(
            snapshots[1]
                .variables
                .contains(&("X".to_owned(), "1".to_owned()))
        );
        assert!(
            snapshots[2]
                .variables
                .contains(&("X".to_owned(), "2".to_owned()))
        );
        assert_eq!(output.trim(), "2");
    }

    #[test]
    fn cancelling_a_paused_debugger_releases_the_worker() {
        use crate::features::execution::{ExecutionEvent, start};
        use gtk::gio::prelude::CancellableExt;

        let source = "ΠΡΟΓΡΑΜΜΑ P\nΑΡΧΗ\nΓΡΑΨΕ 1\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        let program = start(source.to_owned(), Language::Glossa, None, None, true);
        assert!(matches!(
            program.events.recv_timeout(Duration::from_secs(5)).unwrap(),
            ExecutionEvent::Debugger(_)
        ));
        program.cancellable.cancel();
        loop {
            if let ExecutionEvent::Finished { stopped, result } =
                program.events.recv_timeout(Duration::from_secs(5)).unwrap()
            {
                assert!(stopped);
                assert!(result.is_ok());
                break;
            }
        }
    }

    #[test]
    fn stopping_input_releases_worker_and_allows_a_new_session() {
        use crate::features::execution::{ExecutionEvent, start};

        let source =
            "ΠΡΟΓΡΑΜΜΑ P\nΜΕΤΑΒΛΗΤΕΣ\nΑΚΕΡΑΙΕΣ: x\nΑΡΧΗ\nΔΙΑΒΑΣΕ x\nΓΡΑΨΕ x\nΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ";
        let waiting = start(source.to_owned(), Language::Glossa, None, None, false);
        assert!(matches!(
            waiting.events.recv_timeout(Duration::from_secs(5)).unwrap(),
            ExecutionEvent::InputRequested(_)
        ));
        waiting.control.send(ControlAction::Stop).unwrap();
        loop {
            if let ExecutionEvent::Finished { stopped, result } =
                waiting.events.recv_timeout(Duration::from_secs(5)).unwrap()
            {
                assert!(stopped);
                assert!(result.is_ok());
                break;
            }
        }

        let next = start(source.to_owned(), Language::Glossa, None, None, false);
        let mut output = String::new();
        loop {
            match next.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                ExecutionEvent::InputRequested(_) => next.input.send("42".to_owned()).unwrap(),
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { stopped, result } => {
                    assert!(!stopped);
                    assert!(result.is_ok());
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(output, "42\n");
    }

    #[test]
    fn debugger_steps_into_recursive_calls_and_stops_in_the_live_frame() {
        use crate::features::execution::{ExecutionEvent, start};
        let program = start(PROGRAM.to_owned(), Language::Glossa, None, None, true);
        let mut recursive = false;
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Debugger(snapshot) => {
                    if snapshot
                        .variables
                        .iter()
                        .any(|(name, _)| name.starts_with("FACT [2] / "))
                    {
                        assert!(
                            snapshot
                                .variables
                                .iter()
                                .any(|(name, _)| name.starts_with("FACT [1] / "))
                        );
                        recursive = true;
                        program.control.send(ControlAction::Stop).unwrap();
                    } else {
                        program.control.send(ControlAction::Step).unwrap();
                    }
                }
                ExecutionEvent::InputRequested(_) => program.input.send("0".to_owned()).unwrap(),
                ExecutionEvent::Finished { stopped, .. } => {
                    assert!(recursive);
                    assert!(stopped);
                    break;
                }
                _ => {}
            }
        }
    }
}
