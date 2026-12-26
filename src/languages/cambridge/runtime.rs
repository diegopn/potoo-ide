use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Take, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::records::Records;

use cambridge::{FileMode, Host};
use potoo_cambridge_pseudocode_interpreter as cambridge;

use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, InputPrompt, MAX_FILE_BYTES, STOP_SENTINEL, WorkerIo,
    open_regular_read, open_regular_write,
};

enum OpenFile {
    Read(BufReader<Take<File>>),
    Write(BufWriter<File>, u64),
    Random(Records),
}

struct CambridgeHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
    files: HashMap<String, OpenFile>,
    paths: HashMap<String, PathBuf>,
    trace: Option<super::debug_trace::Trace>,
    checkpoint: Option<String>,
    references: super::input::References,
}

fn same_file(left: &Path, right: &Path) -> bool {
    if left == right {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(left), Ok(right)) = (left.metadata(), right.metadata()) {
            return left.dev() == right.dev() && left.ino() == right.ino();
        }
    }
    false
}

impl CambridgeHost<'_> {
    fn poll_stop(&mut self) -> Result<(), String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        Ok(())
    }
}

impl Host for CambridgeHost<'_> {
    fn input(&mut self) -> Result<String, String> {
        self.poll_stop()?;
        self.io.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: None,
            immediate_character: false,
        })
    }

    fn input_value(&mut self, expected: &cambridge::Value) -> Result<cambridge::Value, String> {
        let io = &mut self.io;
        super::input::read_with_references(expected, &mut self.references, |name, kind| {
            if io.poll_stop() {
                io.stopped = true;
                return Err(STOP_SENTINEL.to_owned());
            }
            io.send_input_prompt(InputPrompt {
                variable_name: (!name.is_empty()).then(|| name.to_owned()),
                data_type: Some(kind.to_owned()),
                immediate_character: false,
            })
        })
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.poll_stop()?;
        if self.checkpoint.as_deref() == Some(text) {
            return Ok(());
        }
        if let Some(trace) = &mut self.trace
            && trace.output(text, self.io)?
        {
            return Ok(());
        }
        self.io.write_limited(&format!("{text}\n"));
        Ok(())
    }

    fn random(&mut self, upper_exclusive: f64) -> Result<f64, String> {
        self.poll_stop()?;
        self.random_state ^= self.random_state << 13;
        self.random_state ^= self.random_state >> 7;
        self.random_state ^= self.random_state << 17;
        let unit = (self.random_state >> 11) as f64 / ((1_u64 << 53) as f64);
        Ok(unit * upper_exclusive)
    }

    fn open_file(&mut self, path: &str, mode: FileMode) -> Result<(), String> {
        self.poll_stop()?;
        if self.files.contains_key(path) {
            return Err(format!("O arquivo {path} já está aberto."));
        }
        let resolved = self.io.safe_data_path(path)?;
        if self.paths.values().any(|open| same_file(open, &resolved)) {
            return Err(format!("O arquivo {path} já está aberto."));
        }
        let metadata = match std::fs::metadata(&resolved) {
            Ok(metadata) if !metadata.is_file() => {
                return Err("O arquivo de dados precisa ser um arquivo regular.".to_owned());
            }
            Ok(metadata) if metadata.len() > MAX_FILE_BYTES => {
                return Err("O arquivo de dados excede o limite de 1 MiB.".to_owned());
            }
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        let file = match mode {
            FileMode::Read => OpenFile::Read(BufReader::new(
                open_regular_read(&resolved)
                    .map_err(|error| error.to_string())?
                    .take(MAX_FILE_BYTES),
            )),
            FileMode::Write => OpenFile::Write(
                BufWriter::new(
                    open_regular_write(&resolved, false).map_err(|error| error.to_string())?,
                ),
                0,
            ),
            FileMode::Append => OpenFile::Write(
                BufWriter::new(
                    open_regular_write(&resolved, true).map_err(|error| error.to_string())?,
                ),
                metadata.map_or(0, |metadata| metadata.len()),
            ),
            FileMode::Random => OpenFile::Random(Records::open(resolved.clone())?),
        };
        self.paths.insert(path.to_owned(), resolved);
        self.files.insert(path.to_owned(), file);
        Ok(())
    }

    fn read_file_line(&mut self, path: &str) -> Result<Option<String>, String> {
        self.poll_stop()?;
        let Some(OpenFile::Read(reader)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para leitura.".to_owned());
        };
        let mut line = String::new();
        if reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Ok(None);
        }
        if line.ends_with('\n') {
            line.pop();
        }
        if line.ends_with('\r') {
            line.pop();
        }
        Ok(Some(line))
    }

    fn write_file_line(&mut self, path: &str, line: &str) -> Result<(), String> {
        self.poll_stop()?;
        let Some(OpenFile::Write(writer, size)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para escrita.".to_owned());
        };
        let next_size = size.saturating_add(line.len() as u64).saturating_add(1);
        if next_size > MAX_FILE_BYTES {
            return Err("O arquivo de dados excede o limite de 1 MiB.".to_owned());
        }
        writeln!(writer, "{line}").map_err(|error| error.to_string())?;
        *size = next_size;
        Ok(())
    }

    fn file_eof(&mut self, path: &str) -> Result<bool, String> {
        self.poll_stop()?;
        let Some(OpenFile::Read(reader)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para leitura.".to_owned());
        };
        reader
            .fill_buf()
            .map(|buffer| buffer.is_empty())
            .map_err(|error| error.to_string())
    }

    fn close_file(&mut self, path: &str) -> Result<(), String> {
        let Some(file) = self.files.remove(path) else {
            return Err("O arquivo não está aberto.".to_owned());
        };
        self.paths.remove(path);
        match file {
            OpenFile::Write(mut writer, _) => writer.flush().map_err(|error| error.to_string()),
            OpenFile::Read(_) | OpenFile::Random(_) => Ok(()),
        }
    }

    fn seek_record(&mut self, path: &str, address: i64) -> Result<(), String> {
        self.poll_stop()?;
        let Some(OpenFile::Random(records)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para registros.".to_owned());
        };
        records.seek(address)
    }

    fn read_record(&mut self, path: &str) -> Result<cambridge::Value, String> {
        self.poll_stop()?;
        let Some(OpenFile::Random(records)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para registros.".to_owned());
        };
        records.read()
    }

    fn write_record(&mut self, path: &str, value: &cambridge::Value) -> Result<(), String> {
        self.poll_stop()?;
        let resolved = self.io.safe_data_path(path)?;
        let Some(OpenFile::Random(records)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para registros.".to_owned());
        };
        records.write(&resolved, value)
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    check_cancelled(io)?;
    let parsed = cambridge::parse(source, super::EDITION);
    check_cancelled(io)?;
    let program = parsed.map_err(|diagnostics| convert(diagnostics, DiagnosticKind::Syntax))?;
    let checked = cambridge::check(&program);
    check_cancelled(io)?;
    checked.map_err(|diagnostics| convert(diagnostics, DiagnosticKind::Type))?;
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(1)
        | 1;
    let (program, trace, checkpoint) = if io.debugging {
        let (source, trace) = super::debug_trace::Trace::instrument(source).map_err(|message| {
            vec![ExecutionDiagnostic {
                kind: DiagnosticKind::Runtime,
                message,
                location: None,
            }]
        })?;
        let preparation_error = || {
            vec![ExecutionDiagnostic {
                kind: DiagnosticKind::Runtime,
                message: "Não foi possível preparar a depuração Cambridge.".to_owned(),
                location: None,
            }]
        };
        let program = cambridge::parse(&source, super::EDITION).map_err(|_| preparation_error())?;
        cambridge::check(&program).map_err(|_| preparation_error())?;
        (program, Some(trace), None)
    } else {
        let instrumented =
            super::checkpoints::instrument(source, seed).and_then(|(source, marker)| {
                let program = cambridge::parse(&source, super::EDITION).ok()?;
                cambridge::check(&program).ok()?;
                Some((program, marker))
            });
        match instrumented {
            Some((program, marker)) => (program, None, Some(marker)),
            None => (program, None, None),
        }
    };
    let mut interpreter = cambridge::Interpreter::new(CambridgeHost {
        io,
        random_state: seed,
        files: HashMap::new(),
        paths: HashMap::new(),
        trace,
        checkpoint,
        references: Default::default(),
    });
    let result = interpreter.run_owned(program).map(|_| ());
    drop(interpreter);
    check_cancelled(io)?;
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            io.stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            location: None,
        }]
    })
}

// The interpreter cannot call the host during pure calculations. Check at
// phase boundaries as well as in host operations to discard cancelled results.
fn check_cancelled(io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    if io.stopped || io.poll_stop() {
        io.stopped = true;
        return Err(vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: STOP_SENTINEL.to_owned(),
            location: None,
        }]);
    }
    Ok(())
}

fn convert(
    diagnostics: Vec<cambridge::Diagnostic>,
    kind: DiagnosticKind,
) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind,
            message: diagnostic.message,
            location: Some((diagnostic.span.line, diagnostic.span.column)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::execution::ExecutionEvent;
    use std::sync::mpsc;

    fn worker() -> (
        WorkerIo,
        mpsc::Receiver<ExecutionEvent>,
        mpsc::Sender<crate::features::execution::ControlAction>,
    ) {
        let (events, received) = mpsc::sync_channel(32);
        let (_, input) = mpsc::channel();
        let (control, commands) = mpsc::channel();
        let io = WorkerIo {
            events,
            input,
            control: commands,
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
        (io, received, control)
    }

    #[test]
    fn object_input_works_in_normal_and_step_execution() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        let source = "CLASS Counter\n  DECLARE value : INTEGER\nENDCLASS\nDECLARE counter : Counter\ncounter <- NEW Counter()\nINPUT counter\nOUTPUT counter.value";
        for debugging in [false, true] {
            let program = start(source.into(), Language::Cambridge, None, None, debugging);
            let mut output = String::new();
            let mut inputs = 0;
            loop {
                match program
                    .events
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap()
                {
                    ExecutionEvent::InputRequested(prompt) => {
                        assert!(
                            prompt
                                .variable_name
                                .as_deref()
                                .is_some_and(|n| n.ends_with("value"))
                        );
                        inputs += 1;
                        program.input.send("42".into()).unwrap();
                    }
                    ExecutionEvent::Debugger(_) => {
                        program.control.send(ControlAction::Step).unwrap()
                    }
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Finished { result, stopped } => {
                        result.unwrap();
                        assert!(!stopped);
                        break;
                    }
                    event => panic!("evento inesperado: {event:?}"),
                }
            }
            assert_eq!(inputs, 1);
            assert_eq!(output.trim(), "42");
        }
    }

    #[test]
    fn loop_checkpoints_observe_stop_without_publishing_output() {
        use crate::features::execution::ControlAction;

        let source = "DECLARE i : INTEGER\nFOR i <- 1 TO 100\n  i <- i\nNEXT i";
        let (prepared, marker) = super::super::checkpoints::instrument(source, 1).unwrap();
        let program = cambridge::parse(&prepared, super::super::EDITION).unwrap();
        cambridge::check(&program).unwrap();
        let (mut io, events, control) = worker();
        control.send(ControlAction::Stop).unwrap();
        let host = CambridgeHost {
            io: &mut io,
            random_state: 1,
            files: HashMap::new(),
            paths: HashMap::new(),
            trace: None,
            checkpoint: Some(marker),
            references: Default::default(),
        };
        let error = cambridge::Interpreter::new(host).run(&program).unwrap_err();
        assert_eq!(error.message, STOP_SENTINEL);
        assert!(io.stopped);
        io.flush_output();
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn normal_execution_preserves_calls_and_loops() {
        let source = "DECLARE total : INTEGER\nDECLARE i : INTEGER\nPROCEDURE Increment(BYREF amount : INTEGER)\n  amount <- amount + 1\nENDPROCEDURE\ntotal <- 0\nFOR i <- 1 TO 3\n  CALL Increment(total)\nNEXT i\nOUTPUT total";
        let (mut io, events, _) = worker();
        execute(source, &mut io).unwrap();
        io.flush_output();
        let output = events
            .try_iter()
            .filter_map(|event| match event {
                ExecutionEvent::Output(text) => Some(text),
                _ => None,
            })
            .collect::<String>();
        assert_eq!(output, "3\n");
    }

    #[test]
    fn checkpoints_preserve_output_and_interrupt_each_loop_iteration() {
        use std::cell::RefCell;
        use std::rc::Rc;

        struct RecordingHost {
            marker: Option<String>,
            output: Rc<RefCell<Vec<String>>>,
            checkpoints: Rc<RefCell<usize>>,
            stop_after: Option<usize>,
        }
        impl Host for RecordingHost {
            fn input(&mut self) -> Result<String, String> {
                Err("Entrada indisponível.".to_owned())
            }
            fn random(&mut self, _: f64) -> Result<f64, String> {
                Ok(0.0)
            }
            fn output(&mut self, text: &str) -> Result<(), String> {
                if self.marker.as_deref() == Some(text) {
                    let mut count = self.checkpoints.borrow_mut();
                    *count += 1;
                    if self.stop_after == Some(*count) {
                        return Err(STOP_SENTINEL.to_owned());
                    }
                } else {
                    self.output.borrow_mut().push(text.to_owned());
                }
                Ok(())
            }
        }

        let source = "DECLARE i : INTEGER\nPROCEDURE Inc()\n i <- i + 1\nENDPROCEDURE\ni <- 0\nREPEAT// comentário\n CALL Inc()\nUNTIL i = 4\nOUTPUT \"__potoo_cancel_\", \"checkpoint_0__\"\nOUTPUT i";
        let (prepared, marker) = super::super::checkpoints::instrument(source, 1).unwrap();
        let original = cambridge::parse(source, super::super::EDITION).unwrap();
        let instrumented = cambridge::parse(&prepared, super::super::EDITION).unwrap();
        cambridge::check(&instrumented).unwrap();
        let run = |program, marker, stop_after| {
            let output = Rc::new(RefCell::new(Vec::new()));
            let checkpoints = Rc::new(RefCell::new(0));
            let host = RecordingHost {
                marker,
                output: Rc::clone(&output),
                checkpoints: Rc::clone(&checkpoints),
                stop_after,
            };
            let result = cambridge::Interpreter::new(host).run_owned(program);
            let output = output.borrow().clone();
            let checkpoints = *checkpoints.borrow();
            (result.map(|_| ()), output, checkpoints)
        };
        let (result, expected, _) = run(original, None, None);
        result.unwrap();
        let (result, actual, count) = run(instrumented.clone(), Some(marker.clone()), None);
        result.unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual, ["__potoo_cancel_checkpoint_0__", "4"]);
        assert_eq!(count, 8);
        let (result, output, count) = run(instrumented, Some(marker), Some(3));
        assert_eq!(result.unwrap_err().message, STOP_SENTINEL);
        assert!(output.is_empty());
        assert_eq!(count, 3);
    }

    #[test]
    fn stepping_preserves_output_and_reports_scalar_values() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        let source = "DECLARE total : INTEGER\nDECLARE i : INTEGER\ntotal <- 0\nFOR i <- 1 TO 3\n  total <- total + i\nNEXT i\nOUTPUT total";
        let mut outputs = Vec::new();
        for debugging in [false, true] {
            let program = start(
                source.to_owned(),
                Language::Cambridge,
                None,
                None,
                debugging,
            );
            let mut output = String::new();
            let mut snapshots = Vec::new();
            loop {
                match program
                    .events
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap()
                {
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
                    event => panic!("Evento inesperado: {event:?}"),
                }
            }
            if debugging {
                assert!(snapshots.iter().any(|s| s.line == 5));
                assert!(snapshots.iter().any(|s| {
                    s.variables
                        .iter()
                        .any(|(name, value)| name == "total" && value == "6")
                }));
            } else {
                assert!(snapshots.is_empty());
            }
            outputs.push(output);
        }
        assert_eq!(outputs, ["6\n", "6\n"]);
    }

    #[test]
    fn stepping_handles_nested_record_arrays_and_control_flow() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        let source = r#"TYPE Row
DECLARE score : INTEGER
ENDTYPE
TYPE Group
DECLARE rows : ARRAY[1:2] OF Row
ENDTYPE
DECLARE group1 : Group
DECLARE i : INTEGER
PROCEDURE Add(BYREF amount : INTEGER, BYVAL delta : INTEGER)
  amount <- amount + delta
ENDPROCEDURE
FOR i <- 1 TO 2
  CALL Add(group1.rows[i].score, i)
NEXT i
CASE OF group1.rows[2].score
  2: OUTPUT "done"
  3: OUTPUT "wrong"
  OTHERWISE: OUTPUT "done"
ENDCASE
OUTPUT group1.rows[1].score, group1.rows[2].score"#;
        let mut outputs = Vec::new();
        for debugging in [false, true] {
            let program = start(source.into(), Language::Cambridge, None, None, debugging);
            let mut output = String::new();
            let mut snapshots = Vec::new();
            loop {
                match program
                    .events
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .unwrap()
                {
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
                    event => panic!("Evento inesperado: {event:?}"),
                }
            }
            if debugging {
                assert!(snapshots.iter().any(|s| {
                    s.line == 20
                        && s.variables
                            .iter()
                            .any(|(name, value)| name == "group1.rows[2].score" && value == "2")
                }));
            }
            outputs.push(output);
        }
        assert_eq!(outputs, ["done\n12\n", "done\n12\n"]);
    }

    #[test]
    fn stopping_at_a_step_does_not_execute_the_pending_statement() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        let program = start(
            "OUTPUT 1\nOUTPUT 2".into(),
            Language::Cambridge,
            None,
            None,
            true,
        );
        let timeout = std::time::Duration::from_secs(10);
        assert!(matches!(
            program.events.recv_timeout(timeout).unwrap(),
            ExecutionEvent::Debugger(_)
        ));
        program.control.send(ControlAction::Stop).unwrap();
        loop {
            match program.events.recv_timeout(timeout).unwrap() {
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(stopped);
                    break;
                }
                ExecutionEvent::Output(text) => panic!("Saída após parar: {text}"),
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
    }

    #[test]
    fn stepping_rejects_unsupported_scopes_without_executing() {
        let source = "CLASS Counter\nINVALID\nENDCLASS";
        assert!(super::super::debug_trace::Trace::instrument(source).is_err());
    }

    #[test]
    fn stepping_inspects_public_objects_and_keeps_private_fields_scoped() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        let source = "CLASS Parent\n  DECLARE count : INTEGER\n  PRIVATE DECLARE secret : INTEGER\n  PROCEDURE SetSecret()\n    secret <- 9\n  ENDPROCEDURE\nENDCLASS\nCLASS Child INHERITS Parent\n  DECLARE score : INTEGER\nENDCLASS\nDECLARE item : Child\nitem <- NEW Child()\nitem.count <- 4\nitem.score <- 7\nitem.SetSecret()\nOUTPUT item.count, item.score";
        for debugging in [false, true] {
            let program = start(
                source.to_owned(),
                Language::Cambridge,
                None,
                None,
                debugging,
            );
            let mut output = String::new();
            let mut snapshots = Vec::new();
            loop {
                match program
                    .events
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap()
                {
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
                    event => panic!("Evento inesperado: {event:?}"),
                }
            }
            assert_eq!(output, "47\n");
            if debugging {
                assert!(snapshots.iter().any(|s| {
                    s.variables
                        .iter()
                        .any(|(n, v)| n == "item.count" && v == "4")
                }));
                assert!(snapshots.iter().any(|s| {
                    s.variables
                        .iter()
                        .any(|(n, v)| n == "item.score" && v == "7")
                }));
                assert!(
                    snapshots
                        .iter()
                        .filter(|s| s.line >= 9)
                        .all(|s| s.variables.iter().all(|(n, _)| n != "item.secret"))
                );
                assert!(
                    snapshots
                        .iter()
                        .any(|s| s.line == 5 && s.variables.iter().any(|(n, _)| n == "secret"))
                );
            }
        }
    }

    #[test]
    fn stepping_identifies_visible_scalar_pointer_targets_without_dereferencing() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        let source = "TYPE IntPointer = ^INTEGER\nDECLARE number : INTEGER\nDECLARE pointer : IntPointer\nnumber <- 12\npointer <- ^number\nOUTPUT pointer^\nnumber <- 23\nOUTPUT pointer^";
        for debugging in [false, true] {
            let program = start(
                source.to_owned(),
                Language::Cambridge,
                None,
                None,
                debugging,
            );
            let mut output = String::new();
            let mut snapshots = Vec::new();
            loop {
                match program
                    .events
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap()
                {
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
                    event => panic!("Evento inesperado: {event:?}"),
                }
            }
            assert_eq!(output, "12\n23\n");
            if debugging {
                assert!(snapshots.iter().any(|s| {
                    s.variables
                        .iter()
                        .any(|(n, v)| n == "pointer" && v == "NULL")
                }));
                assert!(snapshots.iter().any(|s| {
                    s.variables
                        .iter()
                        .any(|(n, v)| n == "pointer" && v == "<pointer: number>")
                }));
            }
        }
    }

    #[test]
    fn stepping_identifies_pointers_to_visible_record_fields_and_array_elements() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        let source = "TYPE IntPointer = ^INTEGER\nTYPE Row\nDECLARE score : INTEGER\nDECLARE link : IntPointer\nENDTYPE\nDECLARE rows : ARRAY[1:2] OF Row\nDECLARE pointer : IntPointer\nrows[2].score <- 42\nrows[1].link <- ^rows[2].score\npointer <- ^rows[1].score\nOUTPUT rows[1].link^";
        let program = start(source.into(), Language::Cambridge, None, None, true);
        let mut output = String::new();
        let mut identified = false;
        loop {
            match program
                .events
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    identified |= snapshot.variables.iter().any(|(name, value)| {
                        name == "rows[1].link" && value == "<pointer: rows[2].score>"
                    });
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
        assert!(identified);
        assert_eq!(output, "42\n");
    }

    #[test]
    fn stepping_marks_values_that_cannot_be_safely_captured() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        let source = "DECLARE values : ARRAY[1:33] OF INTEGER\nOUTPUT 7";
        let program = start(source.into(), Language::Cambridge, None, None, true);
        let mut output = String::new();
        let mut marked = false;
        loop {
            match program
                .events
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    marked |= snapshot
                        .variables
                        .iter()
                        .any(|(name, value)| name == "…" && value == "…");
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
        assert!(marked);
        assert_eq!(output, "7\n");
    }

    #[test]
    fn input_can_copy_a_reference_observed_in_the_same_execution() {
        use crate::features::execution::start;
        use crate::languages::model::Language;
        use std::time::Duration;

        let source = "TYPE IntPointer = ^INTEGER\nDECLARE number : INTEGER\nDECLARE first : IntPointer\nDECLARE second : IntPointer\nnumber <- 42\nfirst <- ^number\nINPUT first\nINPUT second\nOUTPUT second^";
        let program = start(source.to_owned(), Language::Cambridge, None, None, false);
        let mut prompts = 0;
        let mut output = String::new();
        loop {
            match program
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
            {
                ExecutionEvent::InputRequested(_) => {
                    program
                        .input
                        .send(if prompts == 0 { "CURRENT" } else { "REF 1" }.into())
                        .unwrap();
                    prompts += 1;
                }
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
        assert_eq!(prompts, 2);
        assert_eq!(output.trim(), "42");
    }

    #[test]
    fn stepping_identifies_named_type_pointer_targets() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;

        let source = "TYPE Season = (Spring, Summer)\nTYPE SeasonPointer = ^Season\nDECLARE currentSeason : Season\nDECLARE pointer : SeasonPointer\ncurrentSeason <- Summer\npointer <- ^currentSeason\nOUTPUT pointer^";
        let program = start(source.to_owned(), Language::Cambridge, None, None, true);
        let mut output = String::new();
        let mut identified = false;
        loop {
            match program
                .events
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap()
            {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Debugger(snapshot) => {
                    identified |= snapshot.variables.iter().any(|(name, value)| {
                        name == "pointer" && value == "<pointer: currentSeason>"
                    });
                    program.control.send(ControlAction::Step).unwrap();
                }
                ExecutionEvent::Finished { result, stopped } => {
                    result.unwrap();
                    assert!(!stopped);
                    break;
                }
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
        assert!(identified);
        assert!(output.contains("Summer"), "{output}");
    }

    #[test]
    fn stop_is_observed_at_host_operations() {
        let (mut io, _, control) = worker();
        control
            .send(crate::features::execution::ControlAction::Stop)
            .unwrap();
        let mut host = CambridgeHost {
            io: &mut io,
            random_state: 1,
            files: HashMap::new(),
            paths: HashMap::new(),
            trace: None,
            checkpoint: None,
            references: Default::default(),
        };
        assert_eq!(host.output("1").unwrap_err(), STOP_SENTINEL);
        assert!(io.stopped);
    }

    #[test]
    fn open_files_reject_aliases_without_truncating_data() {
        let root =
            std::env::temp_dir().join(format!("potoo-cambridge-aliases-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let (mut io, _, _) = worker();
        io.project_root = Some(root.clone());
        let mut host = CambridgeHost {
            io: &mut io,
            random_state: 1,
            files: HashMap::new(),
            paths: HashMap::new(),
            trace: None,
            checkpoint: None,
            references: Default::default(),
        };
        host.open_file("data.txt", FileMode::Write).unwrap();
        host.write_file_line("data.txt", "preservado").unwrap();
        assert!(host.open_file("./data.txt", FileMode::Write).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("data.txt", root.join("link.txt")).unwrap();
            std::fs::hard_link(root.join("data.txt"), root.join("hard.txt")).unwrap();
            assert!(host.open_file("link.txt", FileMode::Write).is_err());
            assert!(host.open_file("hard.txt", FileMode::Write).is_err());
        }
        host.close_file("data.txt").unwrap();
        assert_eq!(
            std::fs::read(root.join("data.txt")).unwrap(),
            b"preservado\n"
        );
        host.open_file("./data.txt", FileMode::Read).unwrap();
        host.close_file("./data.txt").unwrap();
        drop(host);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stop_during_input_and_restart_keep_sessions_separate() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        let running = start(
            "DECLARE x : INTEGER\nOUTPUT 7\nINPUT x\nOUTPUT x".to_owned(),
            Language::Cambridge,
            None,
            None,
            false,
        );
        let timeout = Duration::from_secs(10);
        let mut before_stop = String::new();
        loop {
            match running.events.recv_timeout(timeout).unwrap() {
                ExecutionEvent::Output(text) => before_stop.push_str(&text),
                ExecutionEvent::InputRequested(_) => break,
                event => panic!("Evento inesperado: {event:?}"),
            }
        }
        running.control.send(ControlAction::Stop).unwrap();
        loop {
            match running.events.recv_timeout(timeout).unwrap() {
                ExecutionEvent::Finished { result, stopped } => {
                    assert!(stopped);
                    assert!(result.is_ok());
                    break;
                }
                ExecutionEvent::Output(text) => before_stop.push_str(&text),
                _ => {}
            }
        }
        assert_eq!(before_stop, "7\n");

        let restarted = start(
            "OUTPUT 42".to_owned(),
            Language::Cambridge,
            None,
            None,
            false,
        );
        let mut output = String::new();
        loop {
            match restarted.events.recv_timeout(timeout).unwrap() {
                ExecutionEvent::Output(text) => output.push_str(&text),
                ExecutionEvent::Finished { result, stopped } => {
                    assert!(!stopped);
                    result.unwrap();
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(output, "42\n");
    }

    #[test]
    fn stopping_during_input_closes_open_files() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        let root =
            std::env::temp_dir().join(format!("potoo-cambridge-stop-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let source = "DECLARE x : INTEGER\nOPENFILE \"notes.txt\" FOR WRITE\nWRITEFILE \"notes.txt\", \"saved\"\nINPUT x";
        let running = start(
            source.to_owned(),
            Language::Cambridge,
            None,
            Some(root.clone()),
            false,
        );
        let timeout = Duration::from_secs(10);
        assert!(matches!(
            running.events.recv_timeout(timeout).unwrap(),
            ExecutionEvent::InputRequested(_)
        ));
        running.control.send(ControlAction::Stop).unwrap();
        loop {
            if let ExecutionEvent::Finished { result, stopped } =
                running.events.recv_timeout(timeout).unwrap()
            {
                assert!(stopped);
                result.unwrap();
                break;
            }
        }
        let contents = std::fs::read(root.join("notes.txt")).unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(contents, b"saved\n");
    }

    #[test]
    fn cancellation_is_checked_at_execution_boundaries() {
        use crate::features::execution::ControlAction;
        let (mut io, _, control) = worker();
        control.send(ControlAction::Stop).unwrap();
        let errors = execute("WHILE TRUE\nENDWHILE", &mut io).unwrap_err();
        assert!(io.stopped);
        assert_eq!(errors[0].message, STOP_SENTINEL);
    }

    #[test]
    fn stopping_a_long_calculation_does_not_publish_its_result() {
        use crate::features::execution::{ControlAction, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        let source =
            "DECLARE i : INTEGER\ni <- 0\nWHILE i < 1000000 DO\n i <- i + 1\nENDWHILE\nOUTPUT i";
        let running = start(source.to_owned(), Language::Cambridge, None, None, false);
        running.control.send(ControlAction::Stop).unwrap();
        loop {
            match running
                .events
                .recv_timeout(Duration::from_secs(30))
                .unwrap()
            {
                ExecutionEvent::Finished { result, stopped } => {
                    assert!(stopped);
                    assert!(result.is_ok());
                    break;
                }
                ExecutionEvent::Output(text) => panic!("Saída após cancelamento: {text}"),
                _ => {}
            }
        }
    }

    struct LimitedHost;

    impl Host for LimitedHost {
        fn input(&mut self) -> Result<String, String> {
            Err("Entrada indisponível.".to_owned())
        }
        fn output(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn random(&mut self, _: f64) -> Result<f64, String> {
            Ok(0.0)
        }
    }

    #[test]
    fn hostless_loop_is_bounded_by_the_interpreter_limit() {
        let program = cambridge::parse("WHILE TRUE\nENDWHILE", super::super::EDITION).unwrap();
        let error = cambridge::Interpreter::new(LimitedHost)
            .with_step_limit(20)
            .run_owned(program)
            .unwrap_err();
        assert!(error.message.contains("step limit"), "{error:?}");
    }

    #[test]
    fn random_files_run_through_the_host_and_observe_cancellation() {
        let directory =
            std::env::temp_dir().join(format!("potoo-cambridge-records-{}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        let (mut io, events, control) = worker();
        io.project_root = Some(directory.clone());
        let source = r#"TYPE Student
DECLARE score : INTEGER
ENDTYPE
DECLARE student : Student
OPENFILE "students.dat" FOR RANDOM
student.score <- 42
SEEK "students.dat", 2
PUTRECORD "students.dat", student
student.score <- 0
SEEK "students.dat", 2
GETRECORD "students.dat", student
OUTPUT student.score
CLOSEFILE "students.dat"
"#;
        let result = execute(source, &mut io);
        io.flush_output();
        let output = events
            .try_iter()
            .filter_map(|event| match event {
                ExecutionEvent::Output(text) => Some(text),
                _ => None,
            })
            .collect::<String>();
        let _ = std::fs::remove_dir_all(&directory);
        result.unwrap();
        assert_eq!(output, "42\n");
        control
            .send(crate::features::execution::ControlAction::Stop)
            .unwrap();
        let mut host = CambridgeHost {
            io: &mut io,
            random_state: 1,
            files: HashMap::new(),
            paths: HashMap::new(),
            trace: None,
            checkpoint: None,
            references: Default::default(),
        };
        assert_eq!(host.seek_record("missing", 1).unwrap_err(), STOP_SENTINEL);
        assert!(io.stopped);
    }
}
