use std::cell::Cell;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use potoo_algobox_interpreter::{self as algobox, Value};

use crate::features::execution::WorkerIo;

const FILE_NAME: &str = "algobox-formulas.algobox";
const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_ARGUMENTS: usize = 16;
const MAX_FORMULA_DEPTH: usize = 8;
const MAX_FORMULA_CALLS: usize = 1024;

pub(super) struct Formulas {
    program: algobox::Program,
    source: Arc<str>,
    path: PathBuf,
}

impl Formulas {
    pub(super) fn load(root: Option<&Path>, _debugging: bool) -> Result<Option<Self>, String> {
        let Some(root) = root else { return Ok(None) };
        let path = root.join(FILE_NAME);
        let path = match fs::canonicalize(&path) {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{FILE_NAME}: {error}")),
        };
        let root = fs::canonicalize(root).map_err(|error| error.to_string())?;
        if !path.starts_with(&root) || !path.is_file() {
            return Err(format!("{FILE_NAME}: arquivo fora do projeto ou inválido"));
        }
        let mut source = String::new();
        fs::File::open(&path)
            .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_string(&mut source))
            .map_err(|error| format!("{FILE_NAME}: {error}"))?;
        if source.len() as u64 > MAX_FILE_BYTES {
            return Err(format!("{FILE_NAME}: limite de tamanho excedido"));
        }
        let program = algobox::parse(&source).map_err(|diagnostics| {
            format!(
                "{FILE_NAME}: {}",
                diagnostics
                    .first()
                    .map_or("sintaxe inválida", |d| d.message.as_str())
            )
        })?;
        if !program.has_empty_main() {
            return Err(format!("{FILE_NAME}: o bloco principal deve estar vazio"));
        }
        Ok(Some(Self {
            program,
            source: Arc::from(source),
            path,
        }))
    }

    pub(super) fn call(
        &self,
        name: &str,
        args: &[Value],
        io: &mut WorkerIo,
        depth: usize,
        calls: &Cell<usize>,
    ) -> Result<Option<Value>, String> {
        let name = name.to_ascii_uppercase();
        if name != "F1" && name != "F2" {
            return Ok(None);
        }
        if (name == "F1" && args.len() != 1)
            || (name == "F2" && !(2..=MAX_ARGUMENTS).contains(&args.len()))
        {
            return Err(format!("{name}: quantidade de argumentos inválida"));
        }
        if depth >= MAX_FORMULA_DEPTH || calls.get() >= MAX_FORMULA_CALLS {
            return Err("limite de chamadas de fórmulas excedido".to_owned());
        }
        for arg in args {
            match arg {
                Value::Number(value) if value.is_finite() => (),
                _ => return Err(format!("{name}: argumentos devem ser números finitos")),
            }
        }
        calls.set(calls.get() + 1);
        let host = FormulaHost {
            formulas: self,
            io,
            depth: depth + 1,
            calls,
        };
        let value = algobox::Interpreter::new(host)
            .invoke_function(&self.program, &format!("formule{name}"), args)
            .map_err(|error| format!("{FILE_NAME}: {}", error.message))?;
        match value {
            Value::Number(value) if value.is_finite() => Ok(Some(Value::Number(value))),
            _ => Err(format!("{name}: resultado numérico inválido")),
        }
    }
}

struct FormulaHost<'a> {
    formulas: &'a Formulas,
    io: &'a mut WorkerIo,
    depth: usize,
    calls: &'a Cell<usize>,
}

impl algobox::Host for FormulaHost<'_> {
    fn input(&mut self) -> Result<String, String> {
        Err("entrada não permitida em fórmula".to_owned())
    }

    fn display(&mut self, _value: &Value, _: bool) -> Result<(), String> {
        Err("saída não permitida em fórmula".to_owned())
    }

    fn confirm_continue_after_output_limit(&mut self) -> Result<bool, String> {
        Ok(true)
    }

    fn pause(&mut self) -> Result<(), String> {
        Err("pausa não permitida em fórmula".to_owned())
    }

    fn should_stop(&mut self) -> bool {
        if self.io.poll_stop() {
            self.io.stopped = true;
            true
        } else {
            false
        }
    }

    fn is_debugging(&self) -> bool {
        self.io.debugging
    }

    fn on_statement(&mut self, point: &algobox::ExecutionPoint) -> Result<(), String> {
        use crate::features::execution::{ControlAction, DebugPauseReason, STOP_SENTINEL};
        let snapshot = WorkerIo::execution_snapshot(
            point.location.line,
            point.location.column,
            point
                .variables
                .iter()
                .map(|value| (value.name.clone(), value.value.clone())),
            Some(DebugPauseReason::Step),
        )
        .with_source(
            self.formulas.path.clone(),
            Arc::clone(&self.formulas.source),
        );
        match self.io.await_action(snapshot)? {
            ControlAction::Step => Ok(()),
            ControlAction::Continue => {
                self.io.debugging = false;
                Ok(())
            }
            ControlAction::Stop => {
                self.io.stopped = true;
                Err(STOP_SENTINEL.to_owned())
            }
        }
    }

    fn draw(&mut self, _: &str, _: &[Value]) -> Result<(), String> {
        Err("desenho não permitido em fórmula".to_owned())
    }

    fn random_integer(&mut self, _: i64, _: i64) -> Result<i64, String> {
        Err("aleatoriedade não permitida em fórmula".to_owned())
    }

    fn call_local_function(&mut self, name: &str, args: &[Value]) -> Result<Option<Value>, String> {
        self.formulas
            .call(name, args, self.io, self.depth, self.calls)
    }
}
