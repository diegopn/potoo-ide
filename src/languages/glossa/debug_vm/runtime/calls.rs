use super::value_ops::{matches_type, type_name, type_name_for};
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn call_procedure(
        &mut self,
        name: &str,
        expressions: &[Expression],
        span: Span,
        host: &mut impl Host,
    ) -> Result<(), RunError> {
        let routine = self
            .routines
            .get(name)
            .cloned()
            .ok_or_else(|| Self::error(span, format!("unknown procedure {name}")))?;
        if routine.kind != RoutineKind::Procedure {
            return Err(Self::error(span, format!("{name} is not a procedure")));
        }
        let arguments = self.evaluate_arguments(expressions, host)?;
        self.invoke(&routine, &arguments, span, host).map(|_| ())
    }

    pub(super) fn call_function(
        &mut self,
        name: &str,
        arguments: &[RuntimeArgument],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        let routine = self
            .routines
            .get(name)
            .cloned()
            .ok_or_else(|| Self::error(span, format!("unknown function {name}")))?;
        if !matches!(routine.kind, RoutineKind::Function(_)) {
            return Err(Self::error(span, format!("{name} is not a function")));
        }
        self.invoke(&routine, &arguments, span, host)?
            .ok_or_else(|| Self::error(span, format!("function {name} returned no value")))
    }

    pub(super) fn evaluate_arguments(
        &mut self,
        expressions: &[Expression],
        host: &mut impl Host,
    ) -> Result<Vec<RuntimeArgument>, RunError> {
        let mut arguments = Vec::with_capacity(expressions.len());
        for expression in expressions {
            match expression {
                Expression::Name(name, span) if self.cells.contains_key(name) => {
                    let cell = self.cells.get(name).expect("checked above");
                    if cell.dimensions.is_empty() {
                        arguments.push(RuntimeArgument {
                            value: Some(self.get_resolved(name, &[], *span)?),
                            array: None,
                            output: Some(OutputTarget {
                                name: name.clone(),
                                indexes: Vec::new(),
                                whole_array: false,
                                span: *span,
                            }),
                        });
                    } else {
                        arguments.push(RuntimeArgument {
                            value: None,
                            array: Some(cell.clone()),
                            output: Some(OutputTarget {
                                name: name.clone(),
                                indexes: Vec::new(),
                                whole_array: true,
                                span: *span,
                            }),
                        });
                    }
                }
                Expression::Index(name, indexes, span) => {
                    let indexes = self.indexes(indexes, host)?;
                    let value = self.get_resolved(name, &indexes, *span)?;
                    arguments.push(RuntimeArgument {
                        value: Some(value),
                        array: None,
                        output: Some(OutputTarget {
                            name: name.clone(),
                            indexes,
                            whole_array: false,
                            span: *span,
                        }),
                    });
                }
                _ => arguments.push(RuntimeArgument {
                    value: Some(self.expression(expression, host)?),
                    array: None,
                    output: None,
                }),
            }
        }
        Ok(arguments)
    }

    fn invoke(
        &mut self,
        routine: &Routine,
        arguments: &[RuntimeArgument],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Option<Value>, RunError> {
        if self.call_depth >= 256 {
            return Err(Self::error(span, "subprogram call depth exceeds 256"));
        }
        if arguments.len() != routine.parameters.len() {
            return Err(Self::error(
                span,
                format!(
                    "{} expects {} argument(s), received {}",
                    routine.name,
                    routine.parameters.len(),
                    arguments.len()
                ),
            ));
        }

        let mut frame = HashMap::with_capacity(routine.declarations.len());
        let mut frame_cells = 0usize;
        for declaration in &routine.declarations {
            if frame.contains_key(&declaration.name) {
                return Err(Self::error(
                    declaration.span,
                    format!("duplicate declaration {}", declaration.name),
                ));
            }
            let cell = Cell::new(declaration).map_err(RunError::Runtime)?;
            frame_cells = frame_cells.saturating_add(cell.values.len());
            frame.insert(declaration.name.clone(), cell);
        }
        if self.allocated_cells.saturating_add(frame_cells) > 1_000_000 {
            return Err(Self::error(
                span,
                "active program frames exceed the one-million-cell limit",
            ));
        }

        for (parameter, argument) in routine.parameters.iter().zip(arguments) {
            let cell = frame.get_mut(parameter).ok_or_else(|| {
                Self::error(span, format!("parameter {parameter} is not declared"))
            })?;
            match (
                &cell.dimensions.is_empty(),
                &argument.value,
                &argument.array,
            ) {
                (true, Some(value), None) if matches_type(cell.ty, value) => {
                    cell.values[0] = Some(value.clone());
                }
                (false, None, Some(array))
                    if cell.ty == array.ty && cell.dimensions == array.dimensions =>
                {
                    *cell = array.clone();
                }
                (true, Some(value), None) => {
                    return Err(Self::error(
                        span,
                        format!(
                            "argument for {parameter} has type {}, expected {}",
                            type_name(value),
                            type_name_for(cell.ty)
                        ),
                    ));
                }
                (false, None, Some(array)) => {
                    return Err(Self::error(
                        span,
                        format!(
                            "array argument for {parameter} has type or dimensions incompatible with its declaration ({} elements, {} expected)",
                            array.values.len(),
                            cell.values.len()
                        ),
                    ));
                }
                _ => {
                    return Err(Self::error(
                        span,
                        format!("argument shape does not match parameter {parameter}"),
                    ));
                }
            }
        }

        let mut active_constants = HashMap::with_capacity(routine.constants.len());
        for constant in &routine.constants {
            if frame.contains_key(&constant.name)
                || self.global_constants.contains_key(&constant.name)
                || active_constants.contains_key(&constant.name)
            {
                return Err(Self::error(
                    constant.span,
                    format!("duplicate or conflicting constant {}", constant.name),
                ));
            }
            active_constants.insert(constant.name.clone(), constant.value.clone());
        }

        let prefix = format!("{} [{}] / ", self.frame_name, self.call_depth);
        let caller = self
            .current_cells()
            .into_iter()
            .map(|(name, value)| (format!("{prefix}{name}"), value))
            .collect();
        let previous_name = std::mem::replace(&mut self.frame_name, routine.name.clone());
        self.frames.push(caller);
        let previous_cells = std::mem::replace(&mut self.cells, frame);
        let previous_constants = std::mem::replace(&mut self.constants, active_constants);
        self.allocated_cells += frame_cells;
        self.call_depth += 1;
        let execution = self.block(&routine.statements, host);

        let returned = match (execution.is_ok(), routine.kind) {
            (true, RoutineKind::Function(_)) => {
                match self
                    .cells
                    .get(&routine.name)
                    .and_then(|cell| cell.values.first())
                {
                    Some(Some(value)) => Some(value.clone()),
                    _ => {
                        return self.restore_after_call(
                            previous_cells,
                            previous_constants,
                            previous_name,
                            frame_cells,
                            Err(Self::error(
                                span,
                                format!("function {} did not assign its result", routine.name),
                            )),
                        );
                    }
                }
            }
            _ => None,
        };
        let returned_parameters = if execution.is_ok() && routine.kind == RoutineKind::Procedure {
            let mut returned = Vec::new();
            for (parameter, argument) in routine.parameters.iter().zip(arguments) {
                let Some(target) = argument.output.clone() else {
                    continue;
                };
                let Some(cell) = self.cells.get(parameter) else {
                    continue;
                };
                if cell.dimensions.is_empty() {
                    if let Some(value) = cell.values.first().cloned().flatten() {
                        returned.push(ReturnedArgument::Scalar(target, value));
                    }
                } else {
                    returned.push(ReturnedArgument::Array(target, cell.clone()));
                }
            }
            returned
        } else {
            Vec::new()
        };

        self.frames.pop();
        self.frame_name = previous_name;
        self.cells = previous_cells;
        self.constants = previous_constants;
        self.allocated_cells -= frame_cells;
        self.call_depth -= 1;
        execution?;
        for returned in returned_parameters {
            match returned {
                ReturnedArgument::Scalar(target, value) => {
                    self.assign_resolved(&target.name, &target.indexes, value, target.span)?;
                }
                ReturnedArgument::Array(target, cell) => {
                    self.assign_array_resolved(&target, cell)?;
                }
            }
        }
        Ok(returned)
    }

    fn restore_after_call(
        &mut self,
        cells: HashMap<String, Cell>,
        constants: HashMap<String, Value>,
        previous_name: String,
        frame_cells: usize,
        result: Result<Option<Value>, RunError>,
    ) -> Result<Option<Value>, RunError> {
        self.frames.pop();
        self.frame_name = previous_name;
        self.cells = cells;
        self.constants = constants;
        self.allocated_cells -= frame_cells;
        self.call_depth -= 1;
        result
    }
}
