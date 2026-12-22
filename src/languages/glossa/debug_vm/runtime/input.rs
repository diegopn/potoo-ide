use super::value_ops::type_name_for;
use super::*;

pub(super) fn parse_input(raw: &str, ty: Type, span: Span) -> Result<Value, RunError> {
    let invalid = || {
        Machine::error(
            span,
            format!("cannot read {raw:?} as {}", type_name_for(ty)),
        )
    };
    match ty {
        Type::Integer => raw
            .trim()
            .parse::<i64>()
            .map(Value::Integer)
            .map_err(|_| invalid()),
        Type::Real => match raw.trim().replace(',', ".").parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(Value::Real(value)),
            _ => Err(invalid()),
        },
        Type::Character => Ok(Value::Character(raw.to_owned())),
        Type::Logical => match canonical(raw.trim()).as_str() {
            "ΑΛΗΘΗΣ" => Ok(Value::Logical(true)),
            "ΨΕΥΔΗΣ" => Ok(Value::Logical(false)),
            _ => Err(invalid()),
        },
    }
}
