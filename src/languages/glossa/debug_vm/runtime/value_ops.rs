use super::*;

pub(super) fn matches_type(ty: Type, value: &Value) -> bool {
    matches!(
        (ty, value),
        (Type::Integer, Value::Integer(_))
            | (Type::Real, Value::Real(_))
            | (Type::Character, Value::Character(_))
            | (Type::Logical, Value::Logical(_))
    )
}

pub(super) fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Integer(_) => "integer",
        Value::Real(_) => "real",
        Value::Character(_) => "character",
        Value::Logical(_) => "logical",
    }
}

pub(super) fn type_name_for(value: Type) -> &'static str {
    match value {
        Type::Integer => "integer",
        Type::Real => "real",
        Type::Character => "character",
        Type::Logical => "logical",
    }
}

fn number(value: Value, span: Span) -> Result<f64, RunError> {
    match value {
        Value::Integer(value) => Ok(value as f64),
        Value::Real(value) => Ok(value),
        _ => Err(Machine::error(span, "numeric value required")),
    }
}

fn numeric_result(value: f64, span: Span) -> Result<Value, RunError> {
    if value.is_finite() {
        Ok(Value::Real(value))
    } else {
        Err(Machine::error(span, "numeric result is not finite"))
    }
}

pub(crate) fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "ΗΜ" | "ΣΥΝ" | "ΕΦ" | "Τ_Ρ" | "ΛΟΓ" | "Ε" | "Α_Μ" | "Α_Τ"
    )
}

pub(super) fn builtin(name: &str, arguments: &[Value], span: Span) -> Result<Value, RunError> {
    if arguments.len() != 1 {
        return Err(Machine::error(
            span,
            format!("built-in function {name} expects one argument"),
        ));
    }
    let value = number(arguments[0].clone(), span)?;
    let result = match name {
        "ΗΜ" => value.sin(),
        "ΣΥΝ" => value.cos(),
        "ΕΦ" => value.tan(),
        "Τ_Ρ" => value.sqrt(),
        "ΛΟΓ" => value.ln(),
        "Ε" => value.exp(),
        "Α_Μ" => {
            let truncated = value.trunc();
            if truncated < i64::MIN as f64 || truncated >= i64::MAX as f64 {
                return Err(Machine::error(
                    span,
                    "integer part is outside the supported range",
                ));
            }
            return Ok(Value::Integer(truncated as i64));
        }
        "Α_Τ" => {
            if let Value::Integer(integer) = arguments[0] {
                return integer
                    .checked_abs()
                    .map(Value::Integer)
                    .ok_or_else(|| Machine::error(span, "integer absolute value overflowed"));
            }
            value.abs()
        }
        _ => return Err(Machine::error(span, format!("unknown function {name}"))),
    };
    numeric_result(result, span)
}

pub(super) fn compare(
    left: &Value,
    right: &Value,
    span: Span,
) -> Result<std::cmp::Ordering, RunError> {
    match (left, right) {
        (Value::Integer(left), Value::Integer(right)) => Ok(left.cmp(right)),
        (Value::Real(left), Value::Real(right)) => left
            .partial_cmp(right)
            .ok_or_else(|| Machine::error(span, "cannot compare a non-finite real number")),
        (Value::Integer(left), Value::Real(right)) => (*left as f64)
            .partial_cmp(right)
            .ok_or_else(|| Machine::error(span, "cannot compare a non-finite real number")),
        (Value::Real(left), Value::Integer(right)) => left
            .partial_cmp(&(*right as f64))
            .ok_or_else(|| Machine::error(span, "cannot compare a non-finite real number")),
        (Value::Character(left), Value::Character(right)) => Ok(left.chars().cmp(right.chars())),
        (Value::Logical(left), Value::Logical(right)) => Ok(left.cmp(right)),
        _ => Err(Machine::error(
            span,
            "comparison requires values of compatible types",
        )),
    }
}

pub(super) fn binary(
    operator: &str,
    left: Value,
    right: Value,
    span: Span,
) -> Result<Value, RunError> {
    if ["=", "<>", "<", "<=", ">", ">="].contains(&operator) {
        return comparison_result(operator, &left, &right, span);
    }
    if operator == "ΚΑΙ" || operator == "Ή" {
        return logical_result(operator, left, right, span);
    }
    arithmetic_result(operator, left, right, span)
}

fn comparison_result(
    operator: &str,
    left: &Value,
    right: &Value,
    span: Span,
) -> Result<Value, RunError> {
    use std::cmp::Ordering;
    if matches!(left, Value::Logical(_))
        && matches!(right, Value::Logical(_))
        && !["=", "<>"].contains(&operator)
    {
        return Err(Machine::error(
            span,
            "logical values support only equality and inequality comparisons",
        ));
    }
    let ordering = compare(left, right, span)?;
    let result = match operator {
        "=" => ordering == Ordering::Equal,
        "<>" => ordering != Ordering::Equal,
        "<" => ordering == Ordering::Less,
        "<=" => ordering != Ordering::Greater,
        ">" => ordering == Ordering::Greater,
        ">=" => ordering != Ordering::Less,
        _ => false,
    };
    return Ok(Value::Logical(result));
}

fn logical_result(
    operator: &str,
    left: Value,
    right: Value,
    span: Span,
) -> Result<Value, RunError> {
    let (Value::Logical(left), Value::Logical(right)) = (left, right) else {
        return Err(Machine::error(
            span,
            "logical operators require logical values",
        ));
    };
    return Ok(Value::Logical(if operator == "ΚΑΙ" {
        left && right
    } else {
        left || right
    }));
}

fn arithmetic_result(
    operator: &str,
    left: Value,
    right: Value,
    span: Span,
) -> Result<Value, RunError> {
    match (operator, left, right) {
        ("+", Value::Integer(left), Value::Integer(right)) => left
            .checked_add(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "integer addition overflowed")),
        ("-", Value::Integer(left), Value::Integer(right)) => left
            .checked_sub(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "integer subtraction overflowed")),
        ("*", Value::Integer(left), Value::Integer(right)) => left
            .checked_mul(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "integer multiplication overflowed")),
        ("DIV", Value::Integer(left), Value::Integer(right)) => left
            .checked_div(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "invalid integer division")),
        ("MOD", Value::Integer(left), Value::Integer(right)) => left
            .checked_rem(right)
            .map(Value::Integer)
            .ok_or_else(|| Machine::error(span, "invalid integer remainder")),
        ("^", Value::Integer(left), Value::Integer(right))
            if (0..=u32::MAX as i64).contains(&right) =>
        {
            left.checked_pow(right as u32)
                .map(Value::Integer)
                .ok_or_else(|| Machine::error(span, "integer exponentiation overflowed"))
        }
        (operator, left, right) if ["+", "-", "*", "/", "^"].contains(&operator) => {
            let left = number(left, span)?;
            let right = number(right, span)?;
            let result = match operator {
                "+" => left + right,
                "-" => left - right,
                "*" => left * right,
                "/" if right != 0.0 => left / right,
                "/" => return Err(Machine::error(span, "division by zero")),
                "^" => left.powf(right),
                _ => unreachable!(),
            };
            numeric_result(result, span)
        }
        _ => Err(Machine::error(
            span,
            format!("operator {operator} does not accept these values"),
        )),
    }
}
