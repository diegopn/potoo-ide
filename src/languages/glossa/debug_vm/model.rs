#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Integer,
    Real,
    Character,
    Logical,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Integer(i64),
    Real(f64),
    Character(String),
    Logical(bool),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(f, "{value}"),
            Self::Real(value) => write!(f, "{value}"),
            Self::Character(value) => f.write_str(value),
            Self::Logical(true) => f.write_str("ΑΛΗΘΗΣ"),
            Self::Logical(false) => f.write_str("ΨΕΥΔΗΣ"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Program {
    constants: Vec<Constant>,
    declarations: Vec<Declaration>,
    statements: Vec<Statement>,
    routines: HashMap<String, Arc<Routine>>,
}

#[derive(Clone, Debug)]
struct Constant {
    name: String,
    value: Value,
    span: Span,
}

#[derive(Clone, Debug)]
struct Declaration {
    name: String,
    ty: Type,
    dimensions: Vec<usize>,
    span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoutineKind {
    Procedure,
    Function(Type),
}

#[derive(Clone, Debug)]
struct Routine {
    name: String,
    kind: RoutineKind,
    parameters: Vec<String>,
    constants: Vec<Constant>,
    declarations: Vec<Declaration>,
    statements: Vec<Statement>,
    span: Span,
}

#[derive(Clone, Debug)]
enum CaseAlternative {
    Value(Expression),
    Range(Expression, Expression),
}

#[derive(Clone, Debug)]
enum Statement {
    Assign {
        target: LValue,
        value: Expression,
        span: Span,
    },
    Read {
        targets: Vec<LValue>,
        span: Span,
    },
    Write {
        values: Vec<Expression>,
        span: Span,
    },
    If {
        branches: Vec<(Expression, Vec<Statement>)>,
        otherwise: Vec<Statement>,
        span: Span,
    },
    Select {
        value: Expression,
        cases: Vec<(Vec<CaseAlternative>, Vec<Statement>)>,
        otherwise: Vec<Statement>,
        span: Span,
    },
    Call {
        name: String,
        arguments: Vec<Expression>,
        span: Span,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
        span: Span,
    },
    RepeatUntil {
        body: Vec<Statement>,
        condition: Expression,
        span: Span,
    },
    For {
        variable: String,
        start: Expression,
        end: Expression,
        step: Expression,
        body: Vec<Statement>,
        span: Span,
    },
}

#[derive(Clone, Debug)]
struct LValue {
    name: String,
    indexes: Vec<Expression>,
    span: Span,
}

#[derive(Clone, Debug)]
enum Expression {
    Literal(Value, Span),
    Name(String, Span),
    Index(String, Vec<Expression>, Span),
    Call(String, Vec<Expression>, Span),
    Unary {
        operator: String,
        value: Box<Expression>,
        span: Span,
    },
    Binary {
        operator: String,
        left: Box<Expression>,
        right: Box<Expression>,
        span: Span,
    },
}

impl Expression {
    fn span(&self) -> Span {
        match self {
            Self::Literal(_, span)
            | Self::Name(_, span)
            | Self::Index(_, _, span)
            | Self::Call(_, _, span) => *span,
            Self::Unary { span, .. } | Self::Binary { span, .. } => *span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TokenKind {
    Word(String),
    Number(String),
    Text(String),
    Symbol(String),
    Newline,
    End,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    span: Span,
}
