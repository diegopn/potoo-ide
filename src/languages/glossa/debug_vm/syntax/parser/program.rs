use super::*;

impl Parser {
    pub(super) fn program(&mut self) -> Result<Program, Vec<Diagnostic>> {
        self.skip_newlines();
        self.take_word("ΠΡΟΓΡΑΜΜΑ")?;
        self.take_identifier()?;
        self.end_line()?;
        self.skip_newlines();
        let constants = self.constants_section()?;
        let declarations = self.declarations_section(&constants)?;

        self.take_word("ΑΡΧΗ")?;
        self.end_line()?;
        let statements = self.block(&["ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ"])?;
        self.take_word("ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ")?;
        self.end_line()?;

        let mut routines = HashMap::new();
        loop {
            self.skip_newlines();
            if matches!(self.current().kind, TokenKind::End) {
                break;
            }
            let routine = self.routine()?;
            if routines.contains_key(&routine.name) {
                return Err(vec![Diagnostic {
                    span: routine.span,
                    message: format!("duplicate subprogram {}", routine.name),
                }]);
            }
            routines.insert(routine.name.clone(), Arc::new(routine));
        }
        Ok(Program {
            constants,
            declarations,
            statements,
            routines,
        })
    }

    fn constants_section(&mut self) -> Result<Vec<Constant>, Vec<Diagnostic>> {
        if !self.word_is("ΣΤΑΘΕΡΕΣ") {
            return Ok(Vec::new());
        }
        self.advance();
        self.end_line()?;
        let mut constants = Vec::new();
        loop {
            self.skip_newlines();
            if self.word_is("ΜΕΤΑΒΛΗΤΕΣ") || self.word_is("ΑΡΧΗ") {
                break;
            }
            let (name, span) = self.take_identifier()?;
            self.take_symbol("=")?;
            let value = self.constant_value()?;
            self.end_line()?;
            if constants
                .iter()
                .any(|constant: &Constant| constant.name == name)
            {
                return Err(vec![Diagnostic {
                    span,
                    message: format!("duplicate constant {name}"),
                }]);
            }
            constants.push(Constant { name, value, span });
        }
        Ok(constants)
    }

    fn constant_value(&mut self) -> Result<Value, Vec<Diagnostic>> {
        let negative = if self.symbol_is("-") {
            self.advance();
            true
        } else if self.symbol_is("+") {
            self.advance();
            false
        } else {
            false
        };
        let token = self.advance();
        match token.kind {
            TokenKind::Number(number) => {
                let value = self.numeric_literal(number, token.span)?;
                if negative {
                    match value {
                        Value::Integer(value) => {
                            value.checked_neg().map(Value::Integer).ok_or_else(|| {
                                vec![Diagnostic {
                                    span: token.span,
                                    message: "constant value is out of range".to_owned(),
                                }]
                            })
                        }
                        Value::Real(value) => Ok(Value::Real(-value)),
                        _ => unreachable!(),
                    }
                } else {
                    Ok(value)
                }
            }
            TokenKind::Text(value) if !negative => Ok(Value::Character(value)),
            TokenKind::Word(value) if !negative && value == "ΑΛΗΘΗΣ" => {
                Ok(Value::Logical(true))
            }
            TokenKind::Word(value) if !negative && value == "ΨΕΥΔΗΣ" => {
                Ok(Value::Logical(false))
            }
            _ => self.diagnostic("a symbolic constant must have a literal value"),
        }
    }

    pub(super) fn numeric_literal(
        &mut self,
        number: String,
        span: Span,
    ) -> Result<Value, Vec<Diagnostic>> {
        let mut normalized = number;
        if self.comma_decimal && !normalized.contains('.') && self.symbol_is(",") {
            let comma = self.current().span;
            if let Some(Token {
                kind: TokenKind::Number(fraction),
                span: fraction_span,
            }) = self.tokens.get(self.index + 1).cloned()
            {
                let integer_end = span.column + normalized.len();
                if comma.line == span.line
                    && comma.column == integer_end
                    && fraction_span.line == comma.line
                    && fraction_span.column == comma.column + 1
                {
                    self.advance();
                    normalized.push('.');
                    normalized.push_str(&fraction);
                    self.advance();
                }
            }
        }
        if normalized.contains('.') {
            normalized
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .map(Value::Real)
                .ok_or_else(|| {
                    vec![Diagnostic {
                        span,
                        message: "numeric literal is out of range".to_owned(),
                    }]
                })
        } else {
            normalized.parse::<i64>().map(Value::Integer).map_err(|_| {
                vec![Diagnostic {
                    span,
                    message: "numeric literal is out of range".to_owned(),
                }]
            })
        }
    }

    fn declarations_section(
        &mut self,
        constants: &[Constant],
    ) -> Result<Vec<Declaration>, Vec<Diagnostic>> {
        if !self.word_is("ΜΕΤΑΒΛΗΤΕΣ") {
            return Ok(Vec::new());
        }
        self.advance();
        self.end_line()?;
        let mut declarations = Vec::new();
        loop {
            self.skip_newlines();
            if self.word_is("ΑΡΧΗ") {
                break;
            }
            let ty = match &self.current().kind {
                TokenKind::Word(name) => match name.as_str() {
                    "ΑΚΕΡΑΙΕΣ" => Type::Integer,
                    "ΠΡΑΓΜΑΤΙΚΕΣ" => Type::Real,
                    "ΧΑΡΑΚΤΗΡΕΣ" => Type::Character,
                    "ΛΟΓΙΚΕΣ" => Type::Logical,
                    _ => return self.diagnostic("expected a declared data type or ΑΡΧΗ"),
                },
                _ => return self.diagnostic("expected a declared data type or ΑΡΧΗ"),
            };
            let declaration_span = self.advance().span;
            self.take_symbol(":")?;
            loop {
                let (name, span) = self.take_identifier()?;
                let mut dimensions = Vec::new();
                if self.symbol_is("[") {
                    self.advance();
                    loop {
                        let token = self.advance();
                        let extent = match token.kind {
                            TokenKind::Number(value) => value.parse::<usize>().ok(),
                            TokenKind::Word(name) => constants.iter().find_map(|constant| {
                                if constant.name != name {
                                    return None;
                                }
                                match constant.value {
                                    Value::Integer(value) => usize::try_from(value).ok(),
                                    _ => None,
                                }
                            }),
                            _ => None,
                        }
                        .ok_or_else(|| {
                            vec![Diagnostic {
                                span: token.span,
                                message:
                                    "array extents must be positive integer literals or constants"
                                        .to_owned(),
                            }]
                        })?;
                        if extent == 0 {
                            return self.diagnostic("array extents must be positive");
                        }
                        dimensions.push(extent);
                        if self.symbol_is(",") {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.take_symbol("]")?;
                }
                declarations.push(Declaration {
                    name,
                    ty,
                    dimensions,
                    span,
                });
                if self.symbol_is(",") {
                    self.advance();
                } else {
                    break;
                }
            }
            if self.current().span.line == declaration_span.line {
                self.end_line()?;
            }
        }
        Ok(declarations)
    }

    fn routine(&mut self) -> Result<Routine, Vec<Diagnostic>> {
        self.skip_newlines();
        let keyword = self.advance();
        let kind = match keyword.kind {
            TokenKind::Word(word) if word == "ΔΙΑΔΙΚΑΣΙΑ" => RoutineKind::Procedure,
            TokenKind::Word(word) if word == "ΣΥΝΑΡΤΗΣΗ" => {
                RoutineKind::Function(Type::Integer)
            }
            _ => return self.diagnostic("expected a subprogram definition"),
        };
        let (name, span) = self.take_identifier()?;
        let mut parameters = Vec::new();
        if self.symbol_is("(") {
            self.advance();
            if !self.symbol_is(")") {
                parameters.push(self.take_identifier()?.0);
                while self.symbol_is(",") {
                    self.advance();
                    parameters.push(self.take_identifier()?.0);
                }
            }
            self.take_symbol(")")?;
        }
        let kind = if matches!(kind, RoutineKind::Function(_)) {
            self.take_symbol(":")?;
            RoutineKind::Function(self.singular_type()?)
        } else {
            kind
        };
        self.end_line()?;

        let constants = self.constants_section()?;
        let mut declarations = self.declarations_section(&constants)?;
        self.take_word("ΑΡΧΗ")?;
        self.end_line()?;

        for parameter in &parameters {
            let declaration = declarations.iter().find(|item| item.name == *parameter);
            if declaration.is_none() {
                return Err(vec![Diagnostic {
                    span,
                    message: format!("parameter {parameter} must be declared in ΜΕΤΑΒΛΗΤΕΣ"),
                }]);
            }
        }
        let mut unique_parameters = parameters.clone();
        unique_parameters.sort();
        unique_parameters.dedup();
        if unique_parameters.len() != parameters.len() {
            return Err(vec![Diagnostic {
                span,
                message: "subprogram parameter names must be unique".to_owned(),
            }]);
        }

        if let RoutineKind::Function(return_type) = kind {
            if declarations.iter().any(|item| item.name == name) {
                return Err(vec![Diagnostic {
                    span,
                    message: format!("function result name {name} is already declared"),
                }]);
            }
            declarations.push(Declaration {
                name: name.clone(),
                ty: return_type,
                dimensions: Vec::new(),
                span,
            });
        }

        let terminator = match kind {
            RoutineKind::Procedure => "ΤΕΛΟΣ_ΔΙΑΔΙΚΑΣΙΑΣ",
            RoutineKind::Function(_) => "ΤΕΛΟΣ_ΣΥΝΑΡΤΗΣΗΣ",
        };
        let statements = self.block(&[terminator])?;
        self.take_word(terminator)?;
        self.end_line()?;

        Ok(Routine {
            name,
            kind,
            parameters,
            constants,
            declarations,
            statements,
            span,
        })
    }

    fn singular_type(&mut self) -> Result<Type, Vec<Diagnostic>> {
        match &self.current().kind {
            TokenKind::Word(word) => match word.as_str() {
                "ΑΚΕΡΑΙΑ" => {
                    self.advance();
                    Ok(Type::Integer)
                }
                "ΠΡΑΓΜΑΤΙΚΗ" => {
                    self.advance();
                    Ok(Type::Real)
                }
                "ΧΑΡΑΚΤΗΡΑΣ" => {
                    self.advance();
                    Ok(Type::Character)
                }
                "ΛΟΓΙΚΗ" => {
                    self.advance();
                    Ok(Type::Logical)
                }
                _ => self.diagnostic("expected a function result type"),
            },
            _ => self.diagnostic("expected a function result type"),
        }
    }
}
