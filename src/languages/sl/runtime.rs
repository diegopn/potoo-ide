use crate::features::execution::{
    ControlAction, DebugPauseReason, DiagnosticKind, ExecutionDiagnostic, InputPrompt,
    STOP_SENTINEL, WorkerIo,
};
use potoo_sl_interpreter as sl;

struct SlHost<'a> {
    io: &'a mut WorkerIo,
    next_pause_reason: Option<DebugPauseReason>,
    last_location: (usize, usize),
}

impl sl::Host for SlHost<'_> {
    fn on_line(
        &mut self,
        line: usize,
        column: usize,
        variables: &std::collections::HashMap<String, sl::Value>,
    ) -> Result<(), String> {
        self.last_location = (line, column);
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        if !self.io.debugging {
            return Ok(());
        }
        let reason = self
            .next_pause_reason
            .take()
            .unwrap_or(DebugPauseReason::Debug);
        let snapshot = WorkerIo::execution_snapshot(
            line,
            column,
            variables
                .iter()
                .map(|(name, value)| (name.clone(), value.to_string())),
            Some(reason),
        );
        match self.io.await_action(snapshot)? {
            ControlAction::Continue => self.io.debugging = false,
            ControlAction::Step => self.next_pause_reason = Some(DebugPauseReason::Step),
            ControlAction::Stop => {
                self.io.stopped = true;
                return Err(STOP_SENTINEL.to_owned());
            }
        }
        Ok(())
    }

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

    let mut interpreter = sl::Interpreter::new(SlHost {
        io,
        next_pause_reason: None,
        last_location: (1, 1),
    });
    let result = interpreter.run(&program).map(|_| ());
    let location = interpreter.host().last_location;
    drop(interpreter);
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            io.stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            line: location.0,
            column: location.1,
        }]
    })
}
