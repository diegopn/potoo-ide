use potoo_cambridge_pseudocode_interpreter::{CalendarDate, Value};

const MAX_INPUT_VALUES: usize = 4096;
const MAX_INPUT_DEPTH: usize = 32;
const MAX_REFERENCES: usize = 256;

/// References are obtained from values supplied by the interpreter during
/// input. The interpreter remains responsible for validating their lifetime.
#[derive(Default)]
pub(super) struct References {
    values: Vec<(String, u64)>,
}

impl References {
    fn remember(&mut self, target_type: &str, address: u64) {
        if self.values.len() < MAX_REFERENCES
            && !self
                .values
                .iter()
                .any(|(kind, value)| kind == target_type && *value == address)
        {
            self.values.push((target_type.to_owned(), address));
        }
    }

    fn choices(&self, target_type: &str) -> Vec<usize> {
        self.values
            .iter()
            .enumerate()
            .filter_map(|(index, (kind, _))| (kind == target_type).then_some(index + 1))
            .collect()
    }

    fn resolve(&self, target_type: &str, index: usize) -> Option<u64> {
        let (kind, address) = self.values.get(index.checked_sub(1)?)?;
        (kind == target_type).then_some(*address)
    }
}

#[cfg(test)]
fn read_value(
    expected: &Value,
    read: impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<Value, String> {
    read_with_references(expected, &mut References::default(), read)
}

pub(super) fn read_with_references(
    expected: &Value,
    references: &mut References,
    mut read: impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<Value, String> {
    let mut remaining = MAX_INPUT_VALUES;
    read_at(expected, "", 0, &mut remaining, references, &mut read)
}

fn read_at(
    expected: &Value,
    name: &str,
    depth: usize,
    remaining: &mut usize,
    references: &mut References,
    read: &mut impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<Value, String> {
    if depth > MAX_INPUT_DEPTH || *remaining == 0 {
        return Err("O valor composto excede o limite de entrada.".to_owned());
    }
    *remaining -= 1;
    match expected {
        Value::Array { bounds, values } => {
            if values.len() > *remaining {
                return Err("O vetor excede o limite de entrada.".to_owned());
            }
            let mut result = Vec::with_capacity(values.len());
            for (offset, value) in values.iter().enumerate() {
                let mut remainder = offset;
                let mut indices = vec![0; bounds.len()];
                for (index, &(lower, upper)) in bounds.iter().enumerate().rev() {
                    let width = i128::from(upper) - i128::from(lower) + 1;
                    let width = usize::try_from(width)
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or_else(|| "Limites de vetor inválidos.".to_owned())?;
                    indices[index] = i128::from(lower) + (remainder % width) as i128;
                    remainder /= width;
                }
                let index = indices
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                result.push(read_at(
                    value,
                    &format!("{name}[{index}]"),
                    depth + 1,
                    remaining,
                    references,
                    read,
                )?);
            }
            Ok(Value::Array {
                bounds: bounds.clone(),
                values: result,
            })
        }
        Value::Record { type_name, fields } => {
            let mut result = Vec::with_capacity(fields.len().min(*remaining));
            for (field, value) in fields {
                let field_path = if name.is_empty() {
                    field.clone()
                } else {
                    format!("{name}.{field}")
                };
                result.push((
                    field.clone(),
                    read_at(value, &field_path, depth + 1, remaining, references, read)?,
                ));
            }
            Ok(Value::Record {
                type_name: type_name.clone(),
                fields: result,
            })
        }
        Value::Object { class_name, fields } => {
            let mut result = Vec::with_capacity(fields.len().min(*remaining));
            for (field, value) in fields {
                let field_path = if name.is_empty() {
                    field.clone()
                } else {
                    format!("{name}.{field}")
                };
                result.push((
                    field.clone(),
                    read_at(value, &field_path, depth + 1, remaining, references, read)?,
                ));
            }
            Ok(Value::Object {
                class_name: class_name.clone(),
                fields: result,
            })
        }
        Value::Pointer {
            type_name,
            target_type,
            address,
        } => {
            if let Some(address) = address {
                references.remember(target_type, *address);
            }
            let choices = references.choices(target_type);
            let prompt = if choices.is_empty() {
                "POINTER (NULL/CURRENT)".to_owned()
            } else {
                let indices = choices
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("POINTER (NULL/CURRENT/REF n; n: {indices})")
            };
            let choice = read(name, &prompt)?;
            let choice = choice.trim();
            let address =
                if choice.eq_ignore_ascii_case("NULL") {
                    None
                } else if choice.eq_ignore_ascii_case("CURRENT") && address.is_some() {
                    *address
                } else if let Some(index) = choice
                    .split_once(char::is_whitespace)
                    .filter(|(command, _)| command.eq_ignore_ascii_case("REF"))
                    .and_then(|(_, index)| index.trim().parse::<usize>().ok())
                {
                    Some(references.resolve(target_type, index).ok_or_else(|| {
                        "Referência desconhecida ou de tipo incompatível.".to_owned()
                    })?)
                } else {
                    return Err(
                        "Informe NULL, CURRENT ou REF n para uma referência conhecida.".to_owned(),
                    );
                };
            Ok(Value::Pointer {
                type_name: type_name.clone(),
                target_type: target_type.clone(),
                address,
            })
        }
        Value::Set {
            type_name,
            element_type,
            ..
        } => {
            let count = read(name, "SET size")?
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|count| *count <= *remaining)
                .ok_or_else(|| "O tamanho do conjunto é inválido ou excede o limite.".to_owned())?;
            let mut values = Vec::new();
            for index in 0..count {
                let value = read_at(
                    element_type,
                    &format!("{name}[{}]", index + 1),
                    depth + 1,
                    remaining,
                    references,
                    read,
                )?;
                if !values.contains(&value) {
                    values.push(value);
                }
            }
            Ok(Value::Set {
                type_name: type_name.clone(),
                element_type: element_type.clone(),
                values,
            })
        }
        _ => {
            let kind = match expected {
                Value::Integer(_) => "INTEGER",
                Value::Real(_) => "REAL",
                Value::Character(_) => "CHAR",
                Value::String(_) => "STRING",
                Value::Boolean(_) => "BOOLEAN",
                Value::Date(_) => "DATE",
                Value::Enumeration { type_name, .. } => type_name,
                _ => unreachable!(),
            };
            scalar(expected, &read(name, kind)?)
        }
    }
}

fn scalar(expected: &Value, raw: &str) -> Result<Value, String> {
    let text = raw.trim();
    match expected {
        Value::Integer(_) => text
            .parse()
            .map(Value::Integer)
            .map_err(|_| "Inteiro inválido.".to_owned()),
        Value::Real(_) => text
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(Value::Real)
            .ok_or_else(|| "Número real inválido.".to_owned()),
        Value::Character(_) => {
            let mut chars = raw.trim_end_matches(['\r', '\n']).chars();
            let c = chars
                .next()
                .ok_or_else(|| "Caractere inválido.".to_owned())?;
            if chars.next().is_some() {
                return Err("Caractere inválido.".to_owned());
            }
            Ok(Value::Character(c))
        }
        Value::String(_) => Ok(Value::String(raw.trim_end_matches(['\r', '\n']).to_owned())),
        Value::Boolean(_) if text.eq_ignore_ascii_case("TRUE") => Ok(Value::Boolean(true)),
        Value::Boolean(_) if text.eq_ignore_ascii_case("FALSE") => Ok(Value::Boolean(false)),
        Value::Boolean(_) => Err("Informe TRUE ou FALSE.".to_owned()),
        Value::Date(_) => {
            let parts: Vec<_> = text.split('/').collect();
            let date = (|| {
                if parts.len() != 3
                    || parts[0].len() != 2
                    || parts[1].len() != 2
                    || parts[2].len() != 4
                {
                    return None;
                }
                let day = parts[0].parse::<u8>().ok()?;
                let month = parts[1].parse::<u8>().ok()?;
                let year = parts[2].parse::<u16>().ok()?;
                let days = match month {
                    1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                    4 | 6 | 9 | 11 => 30,
                    2 if year % 400 == 0 || year % 4 == 0 && year % 100 != 0 => 29,
                    2 => 28,
                    _ => return None,
                };
                (year > 0 && day > 0 && day <= days).then_some(CalendarDate { day, month, year })
            })();
            date.map(|date| Value::Date(Some(date)))
                .ok_or_else(|| "Data inválida. Use dd/mm/yyyy.".to_owned())
        }
        Value::Enumeration {
            type_name, members, ..
        } => {
            let (ordinal, member) = members
                .iter()
                .enumerate()
                .find(|(_, member)| member.eq_ignore_ascii_case(text))
                .ok_or_else(|| "Valor enumerado inválido.".to_owned())?;
            Ok(Value::Enumeration {
                type_name: type_name.clone(),
                member: member.clone(),
                ordinal,
                members: members.clone(),
            })
        }
        _ => Err("Tipo de entrada inválido.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn references_are_scoped_to_the_session_and_target_type() {
        let mut references = References::default();
        let integer = Value::Pointer {
            type_name: "IntPointer".into(),
            target_type: "INTEGER".into(),
            address: Some(7),
        };
        read_with_references(&integer, &mut references, |_, _| Ok("CURRENT".into())).unwrap();
        let empty = Value::Pointer {
            type_name: "IntPointer".into(),
            target_type: "INTEGER".into(),
            address: None,
        };
        let copied = read_with_references(&empty, &mut references, |_, prompt| {
            assert!(prompt.contains("REF n"));
            Ok("REF 1".into())
        })
        .unwrap();
        assert_eq!(copied, integer);
        let other = Value::Pointer {
            type_name: "RealPointer".into(),
            target_type: "REAL".into(),
            address: None,
        };
        assert!(read_with_references(&other, &mut references, |_, _| Ok("REF 1".into())).is_err());
        assert!(
            read_with_references(
                &empty,
                &mut References::default(),
                |_, _| Ok("REF 1".into())
            )
            .is_err()
        );
        assert!(read_with_references(&empty, &mut references, |_, _| Ok("999".into())).is_err());
    }

    #[test]
    fn reads_object_fields_and_preserves_only_valid_pointer_choices() {
        let expected = Value::Object {
            class_name: "Counter".into(),
            fields: vec![
                ("count".into(), Value::Integer(0)),
                (
                    "link".into(),
                    Value::Pointer {
                        type_name: "IntPointer".into(),
                        target_type: "INTEGER".into(),
                        address: Some(7),
                    },
                ),
            ],
        };
        let mut answers = VecDeque::from(["42", "CURRENT"]);
        let mut names = Vec::new();
        let value = read_value(&expected, |name, _| {
            names.push(name.to_owned());
            Ok(answers.pop_front().unwrap().to_owned())
        })
        .unwrap();
        assert_eq!(names, ["count", "link"]);
        let Value::Object { fields, .. } = value else {
            panic!("object expected")
        };
        assert_eq!(fields[0].1, Value::Integer(42));
        assert!(matches!(
            fields[1].1,
            Value::Pointer {
                address: Some(7),
                ..
            }
        ));
        let pointer = &fields[1].1;
        assert!(matches!(
            read_value(pointer, |_, _| Ok("NULL".into())).unwrap(),
            Value::Pointer { address: None, .. }
        ));
        assert!(read_value(pointer, |_, _| Ok("999".into())).is_err());
    }

    #[test]
    fn reads_nested_fields_and_declared_array_bounds_in_order() {
        let expected = Value::Record {
            type_name: "Student".into(),
            fields: vec![
                ("name".into(), Value::String(String::new())),
                (
                    "marks".into(),
                    Value::Array {
                        bounds: vec![(0, 1), (3, 4)],
                        values: vec![Value::Integer(0); 4],
                    },
                ),
            ],
        };
        let mut answers = VecDeque::from(["Ana", "1", "2", "3", "4"]);
        let mut prompts = Vec::new();
        let result = read_value(&expected, |name, kind| {
            prompts.push((name.to_owned(), kind.to_owned()));
            Ok(answers.pop_front().unwrap().to_owned())
        })
        .unwrap();
        assert_eq!(
            prompts
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            [
                "name",
                "marks[0,3]",
                "marks[0,4]",
                "marks[1,3]",
                "marks[1,4]"
            ]
        );
        let Value::Record { fields, .. } = result else {
            panic!()
        };
        assert_eq!(fields[0].1, Value::String("Ana".into()));
        let Value::Array { values, .. } = &fields[1].1 else {
            panic!()
        };
        assert_eq!(
            values,
            &[
                Value::Integer(1),
                Value::Integer(2),
                Value::Integer(3),
                Value::Integer(4)
            ]
        );
    }

    #[test]
    fn sets_deduplicate_and_reject_excess_or_cancelled_input() {
        let expected = Value::Set {
            type_name: "Numbers".into(),
            element_type: Box::new(Value::Integer(0)),
            values: vec![],
        };
        let mut answers = VecDeque::from(["3", "2", "2", "4"]);
        let Value::Set { values, .. } = read_value(&expected, |_, _| {
            Ok(answers.pop_front().unwrap().to_owned())
        })
        .unwrap() else {
            panic!()
        };
        assert_eq!(values, [Value::Integer(2), Value::Integer(4)]);
        assert!(read_value(&expected, |_, _| Ok("9999999".into())).is_err());
        assert!(read_value(&expected, |_, _| Err("cancelled".into())).is_err());
    }

    #[test]
    fn validates_dates_and_scalar_types() {
        assert!(scalar(&Value::Date(None), "29/02/2024").is_ok());
        assert!(scalar(&Value::Date(None), "29/02/2023").is_err());
        assert!(scalar(&Value::Boolean(false), "maybe").is_err());
        assert!(scalar(&Value::Character('a'), "ab").is_err());
    }
}
