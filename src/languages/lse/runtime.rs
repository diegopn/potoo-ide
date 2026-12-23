use std::time::{SystemTime, UNIX_EPOCH};

use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, HostRequest, HostValue, InputPrompt, STOP_SENTINEL,
    WorkerIo,
};
use potoo_lse_interpreter::{
    GraphicType, GraphicValue, GraphicsArgument, GraphicsResult, Host, Interpreter, StoredValue,
    SystemArgument, parse,
};

struct LseHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
    trace: Option<super::debug_trace::Trace>,
    external: super::external_trace::ExternalTraces,
    graphics: super::graphics::Graphics,
    graphics_started: bool,
    checkpoint: Option<String>,
    checkpoint_newline: bool,
}

impl LseHost<'_> {
    fn graphics_request(
        &mut self,
        function: &str,
        arguments: Vec<HostValue>,
    ) -> Result<(), String> {
        self.check_stop()?;
        self.io
            .request_host(HostRequest::Graphics {
                function: function.to_owned(),
                arguments,
            })
            .map(|_| ())
    }

    fn present_graphics(&mut self, frame: super::graphics::Frame) -> Result<(), String> {
        if !self.graphics_started {
            self.graphics_request("iniciar_modo_grafico", vec![HostValue::Logical(true)])?;
            self.graphics_request(
                "definir_titulo_janela",
                vec![HostValue::String("LSE".into())],
            )?;
            self.graphics_request(
                "definir_dimensoes_janela",
                vec![HostValue::Integer(640), HostValue::Integer(480)],
            )?;
            self.graphics_started = true;
        }
        self.graphics_request("definir_cor", vec![HostValue::Integer(0xFFFFFF)])?;
        self.graphics_request("limpar", vec![])?;
        self.graphics_request("definir_cor", vec![HostValue::Integer(0)])?;
        let lines = frame
            .pixel_lines(640.0, 480.0)
            .into_iter()
            .map(|(x1, y1, x2, y2)| {
                HostValue::Array(vec![
                    HostValue::Real(x1),
                    HostValue::Real(y1),
                    HostValue::Real(x2),
                    HostValue::Real(y2),
                ])
            })
            .collect();
        self.graphics_request("desenhar_linhas", vec![HostValue::Array(lines)])?;
        self.graphics_request("renderizar", vec![])
    }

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
        if self.checkpoint.as_deref() == Some(text) {
            self.checkpoint_newline = true;
            return Ok(());
        }
        if self.external.output(text, self.io)? {
            return Ok(());
        }
        if let Some(trace) = &mut self.trace
            && trace.output(text, self.io)?
        {
            return Ok(());
        }
        self.io.write_limited(text);
        Ok(())
    }

    fn newline(&mut self, count: usize) -> Result<(), String> {
        self.check_stop()?;
        if std::mem::take(&mut self.checkpoint_newline) {
            return Ok(());
        }
        if self.external.take_newline() {
            return Ok(());
        }
        if let Some(trace) = &mut self.trace
            && std::mem::take(&mut trace.skip_newline)
        {
            return Ok(());
        }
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

    fn system_function(&mut self, name: &str, arguments: &[SystemArgument]) -> Result<f64, String> {
        self.check_stop()?;
        super::system::query(name, arguments, super::system::local_seconds)
    }

    fn execute_program(&mut self, _program: &str, _argument: f64) -> Result<i64, String> {
        self.check_stop()?;
        Err(
            "EXECUTER está indisponível na IDE. A execução de programas externos não é permitida."
                .to_owned(),
        )
    }

    fn store_record(&mut self, file: &str, key: f64, value: StoredValue) -> Result<i64, String> {
        self.check_stop()?;
        if let Some(trace) = &mut self.trace
            && trace.store(file, key, &value)?
        {
            return Ok(0);
        }
        if self.external.store(file, key, &value)? {
            return Ok(0);
        }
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

    fn declare_graphic(&mut self, name: &str, kind: GraphicType) -> Result<GraphicValue, String> {
        self.check_stop()?;
        self.graphics.declare(name, kind)
    }

    fn define_motif(&mut self, code: &str, form: &GraphicValue) -> Result<(), String> {
        self.check_stop()?;
        self.graphics.define_motif(code, form)
    }

    fn graphics_function(
        &mut self,
        name: &str,
        arguments: &[GraphicsArgument],
    ) -> Result<GraphicsResult, String> {
        self.check_stop()?;
        self.graphics.function(name, arguments)
    }

    fn graphics_operator(
        &mut self,
        operator: char,
        left: &GraphicValue,
        right: &GraphicValue,
    ) -> Result<GraphicValue, String> {
        self.check_stop()?;
        self.graphics.operator(operator, left, right)
    }

    fn graphics_command(
        &mut self,
        name: &str,
        arguments: &[GraphicsArgument],
    ) -> Result<(), String> {
        self.check_stop()?;
        if let Some(frame) = self.graphics.command(name, arguments)? {
            self.present_graphics(frame)?;
        }
        Ok(())
    }

    fn load_procedure_source(&mut self, name: &str) -> Result<Option<String>, String> {
        self.check_stop()?;
        let path = format!("{name}.lse");
        if self.io.project_root.is_none() {
            return Ok(None);
        }
        let Some(lines) = self.io.read_data_file(&path)? else {
            return Ok(None);
        };
        let source = lines.join("\n");
        if self.io.debugging {
            let path = self.io.safe_data_path(&path)?;
            return self.external.instrument(path, source).map(Some);
        }
        if let Some(marker) = &self.checkpoint
            && let Some(prepared) = super::checkpoints::instrument_with_marker(&source, marker)
            // The public parser requires a main program, while an external
            // source normally contains procedure definitions only.
            && parse(&format!("1 TERMINER\n{prepared}")).is_ok()
        {
            return Ok(Some(prepared));
        }
        Ok(Some(source))
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = parse(source).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| ExecutionDiagnostic {
                kind: DiagnosticKind::Syntax,
                message: diagnostic.message,
                location: Some((diagnostic.span.line.max(1), diagnostic.span.column.max(1))),
            })
            .collect::<Vec<_>>()
    })?;
    let (program, trace, checkpoint) = if io.debugging {
        let (instrumented, trace) =
            super::debug_trace::Trace::instrument(source).map_err(|message| {
                vec![ExecutionDiagnostic {
                    kind: DiagnosticKind::Runtime,
                    message,
                    location: None,
                }]
            })?;
        let program = parse(&instrumented).map_err(|_| {
            vec![ExecutionDiagnostic {
                kind: DiagnosticKind::Runtime,
                message: "Não foi possível preparar a depuração LSE.".to_owned(),
                location: None,
            }]
        })?;
        (program, Some(trace), None)
    } else {
        let prepared = super::checkpoints::instrument(source)
            .and_then(|(source, marker)| Some((parse(&source).ok()?, marker)));
        match prepared {
            Some((program, marker)) => (program, None, Some(marker)),
            None => (program, None, None),
        }
    };
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;
    let external = if io.debugging {
        super::external_trace::ExternalTraces::new(source)
    } else {
        Default::default()
    };
    let mut interpreter = Interpreter::new(LseHost {
        io,
        random_state: seed,
        trace,
        external,
        graphics: Default::default(),
        graphics_started: false,
        checkpoint,
        checkpoint_newline: false,
    });
    let result = interpreter.run(&program).map(|_| ());
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            interpreter.host_mut().io.stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            location: None,
        }]
    })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::features::execution::ControlAction;

    #[test]
    fn external_procedure_source_receives_checkpoints() {
        let root = std::env::temp_dir().join(format!(
            "potoo-lse-checkpoints-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(
            root.join("loop.lse"),
            "100 PROCEDURE &LOOP()\n110 ALLER EN 110\n120 RETOUR\n",
        )
        .unwrap();
        let (events, _events_rx) = mpsc::sync_channel(1);
        let (_input_tx, input) = mpsc::channel();
        let (control_tx, control) = mpsc::channel();
        let mut io = WorkerIo {
            events,
            input,
            control,
            pending_action: None,
            debugging: false,
            project_root: Some(root.clone()),
            document_path: None,
            robot_world: Default::default(),
            cancellable: gtk::gio::Cancellable::new(),
            output_bytes: 0,
            output_pending: String::new(),
            output_truncated: false,
            stopped: false,
        };
        let marker = "__potoo_lse_test_checkpoint__".to_owned();
        let mut host = LseHost {
            io: &mut io,
            random_state: 1,
            trace: None,
            external: Default::default(),
            graphics: Default::default(),
            graphics_started: false,
            checkpoint: Some(marker.clone()),
            checkpoint_newline: false,
        };
        let prepared = host.load_procedure_source("loop").unwrap().unwrap();
        assert!(prepared.contains(&marker));
        let program = parse(&format!("10 X <- &LOOP()\n20 TERMINER\n{prepared}")).unwrap();
        control_tx.send(ControlAction::Stop).unwrap();
        let error = Interpreter::new(host).run(&program).unwrap_err();
        assert_eq!(error.message, STOP_SENTINEL);
        assert!(io.stopped);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn jump_checkpoints_observe_stop_without_publishing_output() {
        let (prepared, marker) =
            super::super::checkpoints::instrument("10 X <- 1\n20 ALLER EN 20").unwrap();
        let program = parse(&prepared).unwrap();
        let (events, events_rx) = mpsc::sync_channel(1);
        let (_input_tx, input) = mpsc::channel();
        let (control_tx, control) = mpsc::channel();
        control_tx.send(ControlAction::Stop).unwrap();
        let mut io = WorkerIo {
            events,
            input,
            control,
            pending_action: None,
            debugging: false,
            project_root: None,
            document_path: None,
            robot_world: Default::default(),
            cancellable: gtk::gio::Cancellable::new(),
            output_bytes: 0,
            output_pending: String::new(),
            output_truncated: false,
            stopped: false,
        };
        let host = LseHost {
            io: &mut io,
            random_state: 1,
            trace: None,
            external: Default::default(),
            graphics: Default::default(),
            graphics_started: false,
            checkpoint: Some(marker),
            checkpoint_newline: false,
        };
        let error = Interpreter::new(host).run(&program).unwrap_err();
        assert_eq!(error.message, STOP_SENTINEL);
        assert!(io.stopped);
        io.flush_output();
        assert!(events_rx.try_recv().is_err());
    }

    #[test]
    fn lse_graphics_observe_stop_before_reporting_unavailability() {
        let (events, _events_rx) = mpsc::sync_channel(1);
        let (_input_tx, input) = mpsc::channel();
        let (control_tx, control) = mpsc::channel();
        control_tx.send(ControlAction::Stop).unwrap();
        let mut io = WorkerIo {
            events,
            input,
            control,
            pending_action: None,
            debugging: false,
            project_root: None,
            document_path: None,
            robot_world: Default::default(),
            cancellable: gtk::gio::Cancellable::new(),
            output_bytes: 0,
            output_pending: String::new(),
            output_truncated: false,
            stopped: false,
        };
        let mut host = LseHost {
            io: &mut io,
            random_state: 1,
            trace: None,
            external: Default::default(),
            graphics: Default::default(),
            graphics_started: false,
            checkpoint: None,
            checkpoint_newline: false,
        };
        assert_eq!(
            host.declare_graphic("F", GraphicType::Form),
            Err(STOP_SENTINEL.to_owned())
        );
        control_tx.send(ControlAction::Stop).unwrap();
        assert_eq!(
            host.system_function("TEM", &[]),
            Err(STOP_SENTINEL.to_owned())
        );
        control_tx.send(ControlAction::Stop).unwrap();
        assert_eq!(
            host.execute_program("programa", 1.0),
            Err(STOP_SENTINEL.to_owned())
        );
        assert!(host.io.stopped);
    }

    #[test]
    fn external_programs_are_blocked_and_a_new_session_can_run() {
        use crate::features::execution::{ExecutionEvent, start};
        use crate::languages::model::Language;
        use std::time::Duration;

        for (source, expected_error, expected_output) in [
            (
                "10 AFFICHER 'antes'\n20 EXECUTER 'programa', 1, S\n30 AFFICHER 'depois'",
                true,
                "antes",
            ),
            ("10 AFFICHER 'continua'", false, "continua"),
        ] {
            let program = start(source.to_owned(), Language::Lse, None, None, false);
            let mut output = String::new();
            loop {
                match program.events.recv_timeout(Duration::from_secs(5)).unwrap() {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::ReplaceOutput(text) => output = text,
                    ExecutionEvent::Finished { result, stopped } => {
                        assert!(!stopped);
                        if expected_error {
                            let diagnostics = result.unwrap_err();
                            assert!(diagnostics[0].message.contains("EXECUTER"));
                            assert!(diagnostics[0].message.contains("indisponível"));
                            assert!(!output.contains("depois"));
                        } else {
                            result.unwrap();
                        }
                        assert!(output.contains(expected_output), "{output}");
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}
