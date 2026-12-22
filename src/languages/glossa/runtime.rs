//! The pinned API exposes only input and output callbacks. It has no statement
//! events, resumable execution or access to live frames. Step debugging cannot
//! be provided without those facilities. Cancellation is observed at host calls
//! and while waiting for input; computation without host calls runs until the
//! interpreter finishes or reaches its execution limit.
use std::io;

use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, InputPrompt, STOP_SENTINEL, WorkerIo,
};
use potoo_glossa_interpreter::{Host, RunError, Value};

struct GlossaHost<'a> {
    io: &'a mut WorkerIo,
}

impl GlossaHost<'_> {
    fn check_stop(&mut self) -> io::Result<()> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(io::Error::other(STOP_SENTINEL));
        }
        Ok(())
    }
}

impl Host for GlossaHost<'_> {
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            self.check_stop()?;
            let input = self
                .io
                .send_input_prompt(InputPrompt {
                    variable_name: None,
                    data_type: None,
                    immediate_character: false,
                })
                .map_err(io::Error::other)?;
            values.push(input.trim_end_matches(['\r', '\n']).to_owned());
        }
        Ok(values)
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        self.check_stop()?;
        let line = values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        self.io.write_limited(&format!("{line}\n"));
        Ok(())
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = potoo_glossa_interpreter::parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: if diagnostic.message.starts_with("unexpected character")
                    || diagnostic.message == "unterminated character literal"
                {
                    DiagnosticKind::Lexical
                } else {
                    DiagnosticKind::Syntax
                },
                message: diagnostic.message,
                line: diagnostic.span.line,
                column: diagnostic.span.column,
            })
            .collect::<Vec<_>>()
    })?;
    let mut host = GlossaHost { io };
    host.check_stop().map_err(|error| {
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.to_string(),
            line: 1,
            column: 1,
        }]
    })?;
    potoo_glossa_interpreter::execute(&program, &mut host).map_err(|error| match error {
        RunError::Parse(diagnostics) => diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: if diagnostic.message.starts_with("unexpected character")
                    || diagnostic.message == "unterminated character literal"
                {
                    DiagnosticKind::Lexical
                } else {
                    DiagnosticKind::Syntax
                },
                message: diagnostic.message,
                line: diagnostic.span.line,
                column: diagnostic.span.column,
            })
            .collect(),
        RunError::Runtime(error) => vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            line: error.span.line,
            column: error.span.column,
        }],
        RunError::Host(error) => vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.to_string(),
            line: 1,
            column: 1,
        }],
    })
}
