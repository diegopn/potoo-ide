use crate::language_api::HostValue;
use potoo_portugol_interpreter::HostValue as InterpreterValue;

impl From<InterpreterValue> for HostValue {
    fn from(value: InterpreterValue) -> Self {
        match value {
            InterpreterValue::Null => Self::Null,
            InterpreterValue::Integer(value) => Self::Integer(value),
            InterpreterValue::Real(value) => Self::Real(value),
            InterpreterValue::Logical(value) => Self::Logical(value),
            InterpreterValue::Character(value) => Self::Character(value),
            InterpreterValue::String(value) => Self::String(value),
            InterpreterValue::Array(values) => {
                Self::Array(values.into_iter().map(Into::into).collect())
            }
        }
    }
}

impl From<HostValue> for InterpreterValue {
    fn from(value: HostValue) -> Self {
        match value {
            HostValue::Null => Self::Null,
            HostValue::Integer(value) => Self::Integer(value),
            HostValue::Real(value) => Self::Real(value),
            HostValue::Logical(value) => Self::Logical(value),
            HostValue::Character(value) => Self::Character(value),
            HostValue::String(value) => Self::String(value),
            HostValue::Array(values) => Self::Array(values.into_iter().map(Into::into).collect()),
        }
    }
}
