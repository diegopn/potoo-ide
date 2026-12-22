use std::time::{SystemTime, UNIX_EPOCH};

use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, HostRequest, InputPrompt, STOP_SENTINEL, WorkerIo,
};
use potoo_algobox_interpreter::{self as algobox, Value};
use potoo_portugol_interpreter::HostValue;

struct AlgoBoxHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
    graphics_started: bool,
}

impl AlgoBoxHost<'_> {
    fn prompt(&mut self, immediate_character: bool) -> Result<String, String> {
        self.io
            .send_input_prompt(InputPrompt {
                variable_name: None,
                data_type: None,
                immediate_character,
            })
            .map(|input| input.trim_end_matches(['\r', '\n']).to_owned())
    }

    fn graphics(&mut self, function: &str, arguments: Vec<HostValue>) -> Result<(), String> {
        self.io
            .request_host(HostRequest::Graphics {
                function: function.to_owned(),
                arguments,
            })
            .map(|_| ())
    }

    fn start_graphics(&mut self) -> Result<(), String> {
        if !self.graphics_started {
            self.graphics("iniciar_modo_grafico", vec![HostValue::Logical(true)])?;
            self.graphics(
                "definir_titulo_janela",
                vec![HostValue::String("AlgoBox".to_owned())],
            )?;
            self.graphics("definir_cor", vec![HostValue::Integer(0)])?;
            self.graphics("limpar", vec![])?;
            self.graphics_started = true;
        }
        Ok(())
    }
}

impl algobox::Host for AlgoBoxHost<'_> {
    fn input(&mut self) -> Result<String, String> {
        self.prompt(false)
    }

    fn display(&mut self, value: &Value, newline: bool) -> Result<(), String> {
        if self.should_stop() {
            return Err(STOP_SENTINEL.to_owned());
        }
        self.io.write_limited(&value.to_string());
        if newline {
            self.io.write_limited("\n");
        }
        Ok(())
    }

    fn confirm_continue_after_output_limit(&mut self) -> Result<bool, String> {
        self.io
            .write_limited("\n1 000 affichages produits. Continuer ? [c/N] ");
        let response = self.prompt(false)?;
        Ok(matches!(
            response.trim().to_ascii_lowercase().as_str(),
            "c" | "continuer"
        ))
    }

    fn pause(&mut self) -> Result<(), String> {
        self.prompt(true).map(|_| ())
    }

    fn should_stop(&mut self) -> bool {
        if self.io.poll_stop() {
            self.io.stopped = true;
            true
        } else {
            false
        }
    }

    fn draw(&mut self, command: &str, args: &[Value]) -> Result<(), String> {
        self.start_graphics()?;
        if command == "EFFACER_GRAPHIQUE" {
            self.graphics("definir_cor", vec![HostValue::Integer(0)])?;
            self.graphics("limpar", vec![])?;
            return self.graphics("renderizar", vec![]);
        }
        let (shape, color) = command
            .split_once('_')
            .and_then(|_| command.rsplit_once('_'))
            .filter(|(_, suffix)| matches!(*suffix, "Rouge" | "Vert" | "Bleu" | "Blanc"))
            .unwrap_or((command, "Blanc"));
        let color = match color {
            "Rouge" => 0xffff0000u32,
            "Vert" => 0xff00ff00,
            "Bleu" => 0xff0000ff,
            _ => 0xffffffff,
        };
        self.graphics(
            "definir_cor",
            vec![HostValue::Integer(i64::from(color as i32))],
        )?;
        let coordinates = args
            .iter()
            .map(|value| match value {
                Value::Number(number) if number.is_finite() => Ok(HostValue::Real(*number)),
                _ => Err("coordenada gráfica inválida".to_owned()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let function = match (shape, coordinates.len()) {
            ("TRACER_POINT", 2) => "desenhar_ponto",
            ("TRACER_SEGMENT", 4) => "desenhar_linha",
            _ => return Err("comando gráfico AlgoBox desconhecido".to_owned()),
        };
        self.graphics(function, coordinates)?;
        self.graphics("renderizar", vec![])
    }

    fn random_integer(&mut self, lower: i64, upper: i64) -> Result<i64, String> {
        if lower > upper {
            return Err("limites aleatórios inválidos".to_owned());
        }
        let span = (upper as i128 - lower as i128 + 1) as u128;
        let threshold = (u64::MAX as u128 + 1) % span;
        let offset = loop {
            self.random_state ^= self.random_state << 13;
            self.random_state ^= self.random_state >> 7;
            self.random_state ^= self.random_state << 17;
            if (self.random_state as u128) >= threshold {
                break (self.random_state as u128) % span;
            }
        };
        Ok((lower as i128 + offset as i128) as i64)
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = algobox::parse(source).map_err(|diagnostics| {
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
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15)
        | 1;
    let mut interpreter = algobox::Interpreter::new(AlgoBoxHost {
        io,
        random_state: seed,
        graphics_started: false,
    });
    let result = interpreter.run(&program).map(|_| ());
    result.map_err(|error| {
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            // Runtime errors currently have no source location.
            line: 1,
            column: 1,
        }]
    })
}
