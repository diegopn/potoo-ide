use std::io::Write as _;

pub trait Host {
    fn wants_debug_step(&self) -> bool {
        false
    }
    fn debug_step(&mut self, _span: Span, _variables: Vec<(String, String)>) -> io::Result<()> {
        Ok(())
    }
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>>;
    fn write_values(&mut self, values: &[Value]) -> io::Result<()>;
}

#[derive(Debug)]
pub struct RuntimeError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug)]
pub enum RunError {
    Parse(Vec<Diagnostic>),
    Runtime(RuntimeError),
    Host(io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(diagnostics) => {
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index > 0 {
                        f.write_str("\n")?;
                    }
                    write!(f, "{diagnostic}")?;
                }
                Ok(())
            }
            Self::Runtime(error) => write!(f, "{error}"),
            Self::Host(error) => write!(f, "host input/output failed: {error}"),
        }
    }
}

impl std::error::Error for RunError {}

pub fn run(source: &str, host: &mut impl Host) -> Result<(), RunError> {
    let program = parse(source).map_err(RunError::Parse)?;
    execute(&program, host)
}

pub fn execute(program: &Program, host: &mut impl Host) -> Result<(), RunError> {
    Machine::new(program)?.block(&program.statements, host)
}

#[derive(Clone)]
struct OutputTarget {
    name: String,
    indexes: Vec<usize>,
    whole_array: bool,
    span: Span,
}

struct RuntimeArgument {
    value: Option<Value>,
    array: Option<Cell>,
    output: Option<OutputTarget>,
}

enum ReturnedArgument {
    Scalar(OutputTarget, Value),
    Array(OutputTarget, Cell),
}

#[derive(Clone, Debug)]
struct Cell {
    ty: Type,
    dimensions: Vec<usize>,
    values: Vec<Option<Value>>,
}

impl Cell {
    fn new(declaration: &Declaration) -> Result<Self, RuntimeError> {
        let count = declaration
            .dimensions
            .iter()
            .try_fold(1usize, |total, dimension| total.checked_mul(*dimension))
            .ok_or_else(|| RuntimeError {
                span: declaration.span,
                message: "array size exceeds addressable memory".to_owned(),
            })?;
        if count > 1_000_000 {
            return Err(RuntimeError {
                span: declaration.span,
                message: "array exceeds the interpreter's one-million-cell limit".to_owned(),
            });
        }
        Ok(Self {
            ty: declaration.ty,
            dimensions: declaration.dimensions.clone(),
            values: vec![None; count],
        })
    }

    fn offset(&self, indexes: &[usize], span: Span) -> Result<usize, RuntimeError> {
        if self.dimensions.is_empty() {
            if indexes.is_empty() {
                return Ok(0);
            }
            return Err(RuntimeError {
                span,
                message: "a scalar variable cannot be indexed".to_owned(),
            });
        }
        if indexes.len() != self.dimensions.len() {
            return Err(RuntimeError {
                span,
                message: format!(
                    "expected {} array index(es), received {}",
                    self.dimensions.len(),
                    indexes.len()
                ),
            });
        }
        let mut offset = 0usize;
        for (index, dimension) in indexes.iter().zip(&self.dimensions) {
            if *index == 0 || *index > *dimension {
                return Err(RuntimeError {
                    span,
                    message: format!("array index {index} is outside 1..={dimension}"),
                });
            }
            offset = offset
                .checked_mul(*dimension)
                .and_then(|value| value.checked_add(index - 1))
                .ok_or_else(|| RuntimeError {
                    span,
                    message: "array index calculation overflowed".to_owned(),
                })?;
        }
        Ok(offset)
    }
}

struct CallFrame {
    cells: HashMap<String, Cell>,
    constants: HashMap<String, Value>,
    name: String,
    snapshot: std::cell::OnceCell<Vec<(String, String)>>,
}

struct Machine<'a> {
    cells: HashMap<String, Cell>,
    constants: HashMap<String, Value>,
    global_constants: HashMap<String, Value>,
    routines: &'a HashMap<String, Arc<Routine>>,
    steps: usize,
    call_depth: usize,
    allocated_cells: usize,
    frames: Vec<CallFrame>,
    frame_name: String,
}

use super::*;

mod calls;
mod expressions;
mod input;
mod statements;
mod value_ops;

pub(super) use value_ops::is_builtin;

impl<'a> Machine<'a> {
    fn new(program: &'a Program) -> Result<Self, RunError> {
        let mut cells = HashMap::with_capacity(program.declarations.len());
        let mut count = 0usize;
        let mut constants = HashMap::with_capacity(program.constants.len());
        for constant in &program.constants {
            if constants
                .insert(constant.name.clone(), constant.value.clone())
                .is_some()
            {
                return Err(RunError::Runtime(RuntimeError {
                    span: constant.span,
                    message: format!("duplicate constant {}", constant.name),
                }));
            }
        }
        for declaration in &program.declarations {
            if cells.contains_key(&declaration.name) || constants.contains_key(&declaration.name) {
                return Err(RunError::Runtime(RuntimeError {
                    span: declaration.span,
                    message: format!("duplicate or conflicting declaration {}", declaration.name),
                }));
            }
            let cell = Cell::new(declaration).map_err(RunError::Runtime)?;
            count = count.saturating_add(cell.values.len());
            if count > 1_000_000 {
                return Err(RunError::Runtime(RuntimeError {
                    span: declaration.span,
                    message: "program exceeds the interpreter's one-million-cell limit".to_owned(),
                }));
            }
            cells.insert(declaration.name.clone(), cell);
        }
        Ok(Self {
            cells,
            constants: HashMap::new(),
            global_constants: constants,
            routines: &program.routines,
            steps: 0,
            call_depth: 0,
            allocated_cells: count,
            frames: Vec::new(),
            frame_name: "main".to_owned(),
        })
    }

    fn error(span: Span, message: impl Into<String>) -> RunError {
        RunError::Runtime(RuntimeError {
            span,
            message: message.into(),
        })
    }

    fn contains_constant(&self, name: &str) -> bool {
        self.constant(name).is_some()
    }

    fn constant(&self, name: &str) -> Option<&Value> {
        self.constants
            .get(name)
            .or_else(|| self.global_constants.get(name))
    }

    fn tick(&mut self, span: Span) -> Result<(), RunError> {
        self.steps += 1;
        if self.steps > 1_000_000 {
            return Err(Self::error(
                span,
                "execution exceeded the one-million-step safety limit",
            ));
        }
        Ok(())
    }
}

pub struct ConsoleHost;

impl Host for ConsoleHost {
    fn read_values(&mut self, count: usize) -> io::Result<Vec<String>> {
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        let values = if count == 1 {
            vec![line.trim_end_matches(['\r', '\n']).to_owned()]
        } else {
            line.split_whitespace().map(str::to_owned).collect()
        };
        Ok(values)
    }

    fn write_values(&mut self, values: &[Value]) -> io::Result<()> {
        let stdout = io::stdout();
        let mut output = stdout.lock();
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                output.write_all(b" ")?;
            }
            write!(output, "{value}")?;
        }
        output.write_all(b"\n")?;
        output.flush()
    }
}

impl<'a> Machine<'a> {
    fn current_cells(&self) -> Vec<(String, String)> {
        Self::format_cells(&self.cells, &self.constants, &self.global_constants)
    }

    fn format_cells(
        cells: &HashMap<String, Cell>,
        constants: &HashMap<String, Value>,
        global_constants: &HashMap<String, Value>,
    ) -> Vec<(String, String)> {
        let mut result = Vec::new();
        for (name, cell) in cells {
            let value = if cell.dimensions.is_empty() {
                cell.values
                    .first()
                    .and_then(Option::as_ref)
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "—".to_owned())
            } else {
                let values = cell
                    .values
                    .iter()
                    .take(64)
                    .map(|v| {
                        v.as_ref()
                            .map(ToString::to_string)
                            .unwrap_or_else(|| "—".to_owned())
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "[{values}{}]",
                    if cell.values.len() > 64 { ", …" } else { "" }
                )
            };
            result.push((name.clone(), value));
        }
        for (name, value) in global_constants.iter().chain(constants.iter()) {
            result.push((name.clone(), value.to_string()));
        }
        result.sort_by(|a, b| a.0.cmp(&b.0));
        result
    }

    fn visible_cells(&self) -> Vec<(String, String)> {
        let mut result = self.current_cells();
        if self.call_depth > 0 {
            let prefix = format!("{} [{}] / ", self.frame_name, self.call_depth);
            for (name, _) in &mut result {
                *name = format!("{prefix}{name}");
            }
        }
        for (depth, frame) in self.frames.iter().enumerate().rev() {
            let snapshot = frame.snapshot.get_or_init(|| {
                let prefix = format!("{} [{depth}] / ", frame.name);
                Self::format_cells(&frame.cells, &frame.constants, &self.global_constants)
                    .into_iter()
                    .map(|(name, value)| (format!("{prefix}{name}"), value))
                    .collect()
            });
            result.extend(snapshot.iter().cloned());
        }
        result.sort_by(|a, b| a.0.cmp(&b.0));
        result
    }

    fn debug_step(&self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        if host.wants_debug_step() {
            host.debug_step(span, self.visible_cells())
                .map_err(RunError::Host)?;
        }
        Ok(())
    }
}
