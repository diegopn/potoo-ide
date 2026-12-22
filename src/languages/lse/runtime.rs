use std::time::{SystemTime, UNIX_EPOCH};

use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, InputPrompt, STOP_SENTINEL, WorkerIo,
};
use potoo_lse_interpreter::{Host, Interpreter, StoredValue, parse};

struct LseHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
}

impl LseHost<'_> {
    fn check_stop(&mut self) -> Result<(), String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            Err(STOP_SENTINEL.to_owned())
        } else {
            Ok(())
        }
    }
}

impl Host for LseHost<'_> {
    fn input(&mut self) -> Result<String, String> {
        self.check_stop()?;
        let input = self.io.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: None,
            immediate_character: false,
        })?;
        Ok(input.trim_end_matches(['\r', '\n']).to_owned())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.check_stop()?;
        self.io.write_limited(text);
        Ok(())
    }

    fn newline(&mut self, count: usize) -> Result<(), String> {
        self.check_stop()?;
        let mut remaining = count;
        while remaining > 0 {
            let n = remaining.min(1024);
            self.io.write_limited(&"\n".repeat(n));
            remaining -= n;
            if self.io.output_truncated {
                break;
            }
        }
        Ok(())
    }

    fn pause(&mut self, _line: i64) -> Result<(), String> {
        self.input().map(|_| ())
    }

    fn date_time(&mut self) -> Result<String, String> {
        let now = gtk::glib::DateTime::now_local().map_err(|error| error.to_string())?;
        now.format("%d/%m/%y %H:%M:%S")
            .map(|value| value.to_string())
            .map_err(|error| error.to_string())
    }

    fn random_unit(&mut self) -> Result<f64, String> {
        self.random_state ^= self.random_state << 13;
        self.random_state ^= self.random_state >> 7;
        self.random_state ^= self.random_state << 17;
        Ok(((self.random_state as f64 + 0.5) / (u64::MAX as f64 + 1.0))
            .clamp(f64::MIN_POSITIVE, 1.0 - f64::EPSILON))
    }

    fn store_record(&mut self, file: &str, key: f64, value: StoredValue) -> Result<i64, String> {
        self.check_stop()?;
        super::records::store(self.io, file, key, value)
    }

    fn load_record(&mut self, file: &str, key: f64) -> Result<(i64, Option<StoredValue>), String> {
        self.check_stop()?;
        super::records::load(self.io, file, key)
    }

    fn delete_records(&mut self, file: &str, key: Option<f64>) -> Result<i64, String> {
        self.check_stop()?;
        super::records::delete(self.io, file, key)
    }

    fn load_procedure_source(&mut self, name: &str) -> Result<Option<String>, String> {
        self.check_stop()?;
        let path = format!("{name}.lse");
        if self.io.project_root.is_none() {
            return Ok(None);
        }
        Ok(self.io.read_data_file(&path)?.map(|lines| lines.join("\n")))
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: diagnostic.message,
                line: diagnostic.span.line.max(1),
                column: diagnostic.span.column.max(1),
            })
            .collect::<Vec<_>>()
    })?;
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;
    let mut interpreter = Interpreter::new(LseHost {
        io,
        random_state: seed,
    });
    let result = interpreter.run(&program).map(|_| ());
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            interpreter.host_mut().io.stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            line: 1,
            column: 1,
        }]
    })
}
