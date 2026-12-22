use std::io::Read;

use potoo_lse_interpreter::{StoredElementKind, StoredScalar, StoredValue};

use crate::features::execution::{MAX_FILE_BYTES, WorkerIo};

const MAGIC: &[u8] = b"Potoo LSE records 1\n";
type Records = Vec<(f64, StoredValue)>;

fn read(io: &WorkerIo, file: &str) -> Result<Records, String> {
    let path = io.safe_data_path(file)?;
    match std::fs::metadata(&path) {
        Ok(metadata) if !metadata.is_file() => {
            return Err("arquivo LSE precisa ser um arquivo regular".into());
        }
        Ok(metadata) if metadata.len() > MAX_FILE_BYTES => {
            return Err("arquivo LSE excede o limite de 1 MiB".into());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    }
    let handle = match std::fs::File::open(path) {
        Ok(handle) => handle,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let mut bytes = Vec::new();
    handle
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("arquivo LSE excede o limite de 1 MiB".into());
    }
    let mut input = bytes
        .strip_prefix(MAGIC)
        .ok_or("arquivo de registros LSE inválido")?;
    let mut records = Vec::new();
    while !input.is_empty() {
        let key = number(&mut input)?;
        if !key.is_finite() {
            return Err("chave LSE inválida".into());
        }
        let value = match take(&mut input, 1)?[0] {
            0 => StoredValue::Real(number(&mut input)?),
            1 => StoredValue::Text(text(&mut input)?),
            2 => StoredValue::Boolean(boolean(&mut input)?),
            3 => {
                let element_kind = match take(&mut input, 1)?[0] {
                    0 => StoredElementKind::Numeric,
                    1 => StoredElementKind::Text,
                    2 => StoredElementKind::Boolean,
                    _ => return Err("tipo de tabela LSE inválido".into()),
                };
                let rank = take(&mut input, 1)?[0] as usize;
                if !(1..=7).contains(&rank) {
                    return Err("dimensões LSE inválidas".into());
                }
                let mut dimensions = Vec::with_capacity(rank);
                let mut count = 1usize;
                for _ in 0..rank {
                    let dim = size(&mut input)?;
                    count = count
                        .checked_mul(dim)
                        .filter(|n| *n <= 1_000_000)
                        .ok_or("dimensões LSE inválidas")?;
                    dimensions.push(dim);
                }
                let mut elements = Vec::new();
                for _ in 0..count {
                    elements.push(match element_kind {
                        StoredElementKind::Numeric => StoredScalar::Real(number(&mut input)?),
                        StoredElementKind::Text => StoredScalar::Text(text(&mut input)?),
                        StoredElementKind::Boolean => StoredScalar::Boolean(boolean(&mut input)?),
                    });
                }
                StoredValue::Array {
                    dimensions,
                    element_kind,
                    elements,
                }
            }
            _ => return Err("tipo de registro LSE inválido".into()),
        };
        records.push((key, value));
    }
    Ok(records)
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    if input.len() < n {
        return Err("registro LSE incompleto".into());
    }
    let (head, tail) = input.split_at(n);
    *input = tail;
    Ok(head)
}
fn number(input: &mut &[u8]) -> Result<f64, String> {
    Ok(f64::from_le_bytes(take(input, 8)?.try_into().unwrap()))
}
fn size(input: &mut &[u8]) -> Result<usize, String> {
    Ok(u32::from_le_bytes(take(input, 4)?.try_into().unwrap()) as usize)
}
fn text(input: &mut &[u8]) -> Result<String, String> {
    let len = size(input)?;
    String::from_utf8(take(input, len)?.to_vec()).map_err(|_| "texto LSE inválido".into())
}
fn boolean(input: &mut &[u8]) -> Result<bool, String> {
    match take(input, 1)?[0] {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("booleano LSE inválido".into()),
    }
}
fn write_text(out: &mut Vec<u8>, text: &str) -> Result<(), String> {
    let len = u32::try_from(text.len()).map_err(|_| "texto LSE muito grande")?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    Ok(())
}
fn write(io: &WorkerIo, file: &str, records: &Records) -> Result<(), String> {
    let mut out = MAGIC.to_vec();
    for (key, value) in records {
        out.extend_from_slice(&key.to_le_bytes());
        match value {
            StoredValue::Real(n) => {
                out.push(0);
                out.extend_from_slice(&n.to_le_bytes());
            }
            StoredValue::Text(s) => {
                out.push(1);
                write_text(&mut out, s)?;
            }
            StoredValue::Boolean(b) => {
                out.extend_from_slice(&[2, u8::from(*b)]);
            }
            StoredValue::Array {
                dimensions,
                element_kind,
                elements,
            } => {
                if !(1..=7).contains(&dimensions.len()) {
                    return Err("dimensões LSE inválidas".into());
                }
                out.extend_from_slice(&[
                    3,
                    match element_kind {
                        StoredElementKind::Numeric => 0,
                        StoredElementKind::Text => 1,
                        StoredElementKind::Boolean => 2,
                    },
                    dimensions.len() as u8,
                ]);
                for dimension in dimensions {
                    out.extend_from_slice(
                        &u32::try_from(*dimension)
                            .map_err(|_| "dimensão LSE inválida")?
                            .to_le_bytes(),
                    );
                }
                for element in elements {
                    match element {
                        StoredScalar::Real(n) => out.extend_from_slice(&n.to_le_bytes()),
                        StoredScalar::Text(s) => write_text(&mut out, s)?,
                        StoredScalar::Boolean(b) => out.push(u8::from(*b)),
                    }
                    if out.len() as u64 > MAX_FILE_BYTES {
                        return Err("arquivo LSE excede o limite de 1 MiB".into());
                    }
                }
            }
        }
        if out.len() as u64 > MAX_FILE_BYTES {
            return Err("arquivo LSE excede o limite de 1 MiB".into());
        }
    }
    let path = io.safe_data_path(file)?;
    std::fs::write(path, out).map_err(|error| error.to_string())
}

pub(super) fn store(
    io: &WorkerIo,
    file: &str,
    key: f64,
    value: StoredValue,
) -> Result<i64, String> {
    if !key.is_finite() {
        return Err("chave LSE inválida".into());
    }
    let mut records = read(io, file)?;
    if let Some((_, stored)) = records.iter_mut().find(|(k, _)| *k == key) {
        *stored = value;
    } else {
        records.push((key, value));
    }
    write(io, file, &records)?;
    Ok(0)
}
pub(super) fn load(
    io: &WorkerIo,
    file: &str,
    key: f64,
) -> Result<(i64, Option<StoredValue>), String> {
    if !key.is_finite() {
        return Err("chave LSE inválida".into());
    }
    let value = read(io, file)?
        .into_iter()
        .find(|(k, _)| *k == key)
        .map(|(_, value)| value);
    Ok((i64::from(value.is_none()), value))
}
pub(super) fn delete(io: &WorkerIo, file: &str, key: Option<f64>) -> Result<i64, String> {
    if key.is_some_and(|k| !k.is_finite()) {
        return Err("chave LSE inválida".into());
    }
    let mut records = read(io, file)?;
    let before = records.len();
    records.retain(|(k, _)| key.is_some_and(|key| key != *k));
    if records.len() == before {
        return Ok(1);
    }
    write(io, file, &records)?;
    Ok(0)
}
