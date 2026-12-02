use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, InputPrompt, STOP_SENTINEL, WorkerIo,
};
use potoo_sl_interpreter as sl;

struct SlHost<'a> {
    io: &'a mut WorkerIo,
}

impl sl::Host for SlHost<'_> {
    fn input(&mut self) -> Result<String, String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        self.io.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: None,
            immediate_character: false,
        })
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        self.io.write_limited(text);
        Ok(())
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = sl::parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: diagnostic.message,
                line: diagnostic.span.line,
                column: diagnostic.span.column,
            })
            .collect::<Vec<_>>()
    })?;

    sl::Interpreter::new(SlHost { io })
        .run(&program)
        .map(|_| ())
        .map_err(|error| {
            if error.message == STOP_SENTINEL {
                io.stopped = true;
            }
            vec![ExecutionDiagnostic {
                kind: DiagnosticKind::Runtime,
                message: error.message,
                line: 1,
                column: 1,
            }]
        })
}
