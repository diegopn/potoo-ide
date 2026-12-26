use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use potoo_algobox_interpreter::{self as algobox, Value};

use crate::features::execution::WorkerIo;

use super::debug_trace::{Trace, source_body};

const FILE_NAME: &str = "algobox-formulas.algobox";
const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_ARGUMENTS: usize = 16;
const MAX_FORMULA_DEPTH: usize = 8;
const MAX_FORMULA_CALLS: usize = 1024;

pub(super) struct Formulas {
    functions: String,
    source: Arc<str>,
    path: PathBuf,
    debugging: bool,
    debug_functions: RefCell<Option<Result<(Rc<str>, Trace), String>>>,
    programs: RefCell<HashMap<(String, usize), Rc<algobox::Program>>>,
}

impl Formulas {
    pub(super) fn load(root: Option<&Path>, debugging: bool) -> Result<Option<Self>, String> {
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
        algobox::parse(&source).map_err(|diagnostics| {
            format!(
                "{FILE_NAME}: {}",
                diagnostics
                    .first()
                    .map_or("sintaxe inválida", |d| d.message.as_str())
            )
        })?;
        // The configuration contains functions only. Its main block is never executed.
        let mut lines = source.lines();
        let mut functions = String::new();
        let mut found = false;
        for line in lines.by_ref() {
            if source_body(line).eq_ignore_ascii_case("VARIABLES") {
                found = true;
                break;
            }
            functions.push_str(line);
            functions.push('\n');
        }
        let tail: Vec<_> = std::iter::once("VARIABLES")
            .chain(
                lines
                    .map(source_body)
                    .filter(|line| !line.is_empty() && !line.starts_with("//")),
            )
            .collect();
        if !found
            || tail.len() != 3
            || !tail[1].eq_ignore_ascii_case("DEBUT_ALGORITHME")
            || !tail[2].eq_ignore_ascii_case("FIN_ALGORITHME")
        {
            return Err(format!("{FILE_NAME}: o bloco principal deve estar vazio"));
        }
        Ok(Some(Self {
            functions,
            source: Arc::from(source),
            path,
            debugging,
            debug_functions: RefCell::new(None),
            programs: RefCell::new(HashMap::new()),
        }))
    }

    fn debug_functions(&self) -> Result<(Rc<str>, Trace), String> {
        let mut cached = self.debug_functions.borrow_mut();
        if cached.is_none() {
            let result = Trace::instrument(&self.source).and_then(|(instrumented, trace)| {
                let mut functions = String::new();
                let mut found = false;
                for line in instrumented.lines() {
                    if source_body(line).eq_ignore_ascii_case("VARIABLES") {
                        found = true;
                        break;
                    }
                    functions.push_str(line);
                    functions.push('\n');
                }
                if !found {
                    return Err(format!("{FILE_NAME}: bloco de variáveis ausente"));
                }
                Ok((
                    Rc::from(functions),
                    trace.with_source(self.path.clone(), Arc::clone(&self.source)),
                ))
            });
            *cached = Some(result);
        }
        cached.as_ref().unwrap().clone()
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
        let mut inputs = VecDeque::new();
        for arg in args {
            match arg {
                Value::Number(value) if value.is_finite() => inputs.push_back(value.to_string()),
                _ => return Err(format!("{name}: argumentos devem ser números finitos")),
            }
        }
        calls.set(calls.get() + 1);
        let (functions, trace) = if self.debugging {
            let (functions, trace) = self.debug_functions()?;
            (Some(functions), Some(trace))
        } else {
            (None, None)
        };
        let key = (name.clone(), args.len());
        let cached = self.programs.borrow().get(&key).cloned();
        let program = match cached {
            Some(program) => program,
            None => {
                let arguments: Vec<_> = (0..args.len()).map(|i| format!("argumento{i}")).collect();
                let mut source = functions.as_deref().unwrap_or(&self.functions).to_owned();
                source.push_str("VARIABLES\n");
                for argument in &arguments {
                    source.push_str(&format!("{argument} EST_DU_TYPE NOMBRE\n"));
                }
                source.push_str("resultadointerno EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\n");
                for argument in &arguments {
                    source.push_str(&format!("LIRE {argument}\n"));
                }
                source.push_str(&format!(
                    "resultadointerno PREND_LA_VALEUR formule{name}({})\nFIN_ALGORITHME\n",
                    arguments.join(", ")
                ));
                let program = Rc::new(algobox::parse(&source).map_err(|diagnostics| {
                    format!(
                        "{FILE_NAME}: {}",
                        diagnostics
                            .first()
                            .map_or("sintaxe inválida", |d| d.message.as_str())
                    )
                })?);
                self.programs.borrow_mut().insert(key, program.clone());
                program
            }
        };
        let host = FormulaHost {
            formulas: self,
            io,
            inputs,
            depth: depth + 1,
            calls,
            trace,
        };
        let execution = algobox::Interpreter::new(host)
            .run(&program)
            .map_err(|error| format!("{FILE_NAME}: {}", error.message))?;
        match execution.variables.get("resultadointerno") {
            Some(Value::Number(value)) if value.is_finite() => Ok(Some(Value::Number(*value))),
            _ => Err(format!("{name}: resultado numérico inválido")),
        }
    }
}

struct FormulaHost<'a> {
    formulas: &'a Formulas,
    io: &'a mut WorkerIo,
    inputs: VecDeque<String>,
    depth: usize,
    calls: &'a Cell<usize>,
    trace: Option<Trace>,
}

impl algobox::Host for FormulaHost<'_> {
    fn input(&mut self) -> Result<String, String> {
        self.inputs
            .pop_front()
            .ok_or_else(|| "entrada não permitida em fórmula".to_owned())
    }

    fn display(&mut self, value: &Value, _: bool) -> Result<(), String> {
        if let Some(trace) = &mut self.trace {
            if trace.output(&value.to_string(), self.io)? {
                return Ok(());
            }
        }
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
