//! Version 1 stores a magic header, a little-endian record count, and pairs
//! of one-based addresses and tagged values. Strings are length-prefixed UTF-8.
//! Nested records, arrays, sets and enumerations retain their type metadata.
//! Object references and pointers cannot be persisted.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::features::execution::{MAX_FILE_BYTES, open_regular_read};
use potoo_cambridge_pseudocode_interpreter::{CalendarDate, Value};

const MAGIC: &[u8] = b"PTREC001";
const MAX_RECORDS: u64 = 4096;
const MAX_DEPTH: usize = 32;
const MAX_ITEMS: usize = 65_536;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

pub(super) struct Records {
    path: PathBuf,
    original: Option<Vec<u8>>,
    values: BTreeMap<u64, Value>,
    position: u64,
}

impl Records {
    pub(super) fn open(path: PathBuf) -> Result<Self, String> {
        let original = read_file(&path)?;
        let values = match &original {
            Some(bytes) => decode(bytes)?,
            None => BTreeMap::new(),
        };
        Ok(Self {
            path,
            original,
            values,
            position: 1,
        })
    }

    pub(super) fn seek(&mut self, position: i64) -> Result<(), String> {
        let position =
            u64::try_from(position).map_err(|_| "Endereço de registro inválido.".to_owned())?;
        if !(1..=MAX_RECORDS).contains(&position) {
            return Err("Endereço de registro fora do limite.".to_owned());
        }
        self.position = position;
        Ok(())
    }

    pub(super) fn read(&mut self) -> Result<Value, String> {
        let value = self
            .values
            .get(&self.position)
            .ok_or_else(|| "O registro solicitado não existe.".to_owned())?
            .clone();
        self.position += 1;
        Ok(value)
    }

    pub(super) fn write(&mut self, resolved: &Path, value: &Value) -> Result<(), String> {
        if resolved != self.path {
            return Err("O caminho do arquivo de registros mudou.".to_owned());
        }
        if !matches!(value, Value::Record { .. }) || self.position > MAX_RECORDS {
            return Err("Registro ou endereço inválido.".to_owned());
        }
        let old = self.values.insert(self.position, value.clone());
        let result = encode(&self.values).and_then(|bytes| {
            decode(&bytes)?;
            if read_file(&self.path)? != self.original {
                return Err("O arquivo de registros foi alterado externamente.".to_owned());
            }
            replace_file(&self.path, &bytes, self.original.is_some())?;
            self.original = Some(bytes);
            Ok(())
        });
        if let Err(error) = result {
            if let Some(old) = old {
                self.values.insert(self.position, old);
            } else {
                self.values.remove(&self.position);
            }
            return Err(error);
        }
        self.position += 1;
        Ok(())
    }
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err("O arquivo de registros precisa ser um arquivo regular.".to_owned());
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    }
    let file = match open_regular_read(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("O arquivo de registros precisa ser um arquivo regular.".to_owned());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("O arquivo de registros excede o limite de 1 MiB.".to_owned());
    }
    Ok(Some(bytes))
}

// Write a complete temporary file before replacing a validated record file.
fn replace_file(path: &Path, bytes: &[u8], exists: bool) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "Caminho inválido.".to_owned())?;
    let mut temp = None;
    for _ in 0..32 {
        let name = format!(
            ".records-{}-{}.tmp",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        );
        let candidate = parent.join(name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp = Some((candidate, file));
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    let (temp_path, mut file) =
        temp.ok_or_else(|| "Não foi possível criar o arquivo temporário.".to_owned())?;
    let result = (|| -> std::io::Result<()> {
        if exists {
            file.set_permissions(fs::metadata(path)?.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if exists {
            fs::rename(&temp_path, path)?;
        } else {
            // A hard link creates the destination without replacing a concurrent file.
            fs::hard_link(&temp_path, path)?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(&temp_path);
    result.map_err(|e| e.to_string())
}

struct Encoder(Vec<u8>);

impl Encoder {
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.0.len().saturating_add(bytes.len()) as u64 > MAX_FILE_BYTES {
            return Err("O arquivo de registros excede o limite de 1 MiB.".to_owned());
        }
        self.0.extend_from_slice(bytes);
        Ok(())
    }
    fn count(&mut self, count: usize) -> Result<(), String> {
        if count > MAX_ITEMS {
            return Err(invalid());
        }
        self.bytes(&(count as u32).to_le_bytes())
    }
    fn text(&mut self, text: &str) -> Result<(), String> {
        self.count(text.len())?;
        self.bytes(text.as_bytes())
    }
    fn value(&mut self, value: &Value, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err(invalid());
        }
        match value {
            Value::Integer(n) => {
                self.bytes(&[0])?;
                self.bytes(&n.to_le_bytes())
            }
            Value::Real(n) => {
                self.bytes(&[1])?;
                self.bytes(&n.to_bits().to_le_bytes())
            }
            Value::Character(c) => {
                self.bytes(&[2])?;
                self.bytes(&(*c as u32).to_le_bytes())
            }
            Value::String(s) => {
                self.bytes(&[3])?;
                self.text(s)
            }
            Value::Boolean(b) => self.bytes(&[4, u8::from(*b)]),
            Value::Date(date) => {
                self.bytes(&[5, u8::from(date.is_some())])?;
                if let Some(date) = date {
                    self.bytes(&date.year.to_le_bytes())?;
                    self.bytes(&[date.month, date.day])?;
                }
                Ok(())
            }
            Value::Enumeration {
                type_name,
                member,
                ordinal,
                members,
            } => {
                self.bytes(&[6])?;
                self.text(type_name)?;
                self.text(member)?;
                self.count(*ordinal)?;
                self.count(members.len())?;
                for member in members {
                    self.text(member)?;
                }
                Ok(())
            }
            Value::Array { bounds, values } => {
                self.bytes(&[7])?;
                self.count(bounds.len())?;
                for (low, high) in bounds {
                    self.bytes(&low.to_le_bytes())?;
                    self.bytes(&high.to_le_bytes())?;
                }
                self.count(values.len())?;
                for value in values {
                    self.value(value, depth + 1)?;
                }
                Ok(())
            }
            Value::Record { type_name, fields } => {
                self.bytes(&[8])?;
                self.text(type_name)?;
                self.count(fields.len())?;
                for (name, value) in fields {
                    self.text(name)?;
                    self.value(value, depth + 1)?;
                }
                Ok(())
            }
            Value::Set {
                type_name,
                element_type,
                values,
            } => {
                self.bytes(&[9])?;
                self.text(type_name)?;
                self.value(element_type, depth + 1)?;
                self.count(values.len())?;
                for value in values {
                    self.value(value, depth + 1)?;
                }
                Ok(())
            }
            Value::Object { .. } | Value::Pointer { .. } => {
                Err("Objetos e ponteiros não podem ser armazenados em registros.".to_owned())
            }
        }
    }
}

fn encode(values: &BTreeMap<u64, Value>) -> Result<Vec<u8>, String> {
    let mut out = Encoder(Vec::new());
    out.bytes(MAGIC)?;
    out.count(values.len())?;
    for (address, value) in values {
        out.bytes(&address.to_le_bytes())?;
        out.value(value, 0)?;
    }
    Ok(out.0)
}

fn invalid() -> String {
    "Formato de arquivo de registros inválido.".to_owned()
}

struct Decoder<'a> {
    bytes: &'a [u8],
    items: usize,
}

impl<'a> Decoder<'a> {
    fn take(&mut self, size: usize) -> Result<&'a [u8], String> {
        if size > self.bytes.len() {
            return Err(invalid());
        }
        let (head, tail) = self.bytes.split_at(size);
        self.bytes = tail;
        Ok(head)
    }
    fn number<const N: usize>(&mut self) -> Result<[u8; N], String> {
        self.take(N)?.try_into().map_err(|_| invalid())
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.number::<1>()?[0])
    }
    fn count(&mut self) -> Result<usize, String> {
        let count = u32::from_le_bytes(self.number()?) as usize;
        if count > MAX_ITEMS {
            return Err(invalid());
        }
        Ok(count)
    }
    fn text(&mut self) -> Result<String, String> {
        let count = self.count()?;
        String::from_utf8(self.take(count)?.to_vec()).map_err(|_| invalid())
    }
    fn value(&mut self, depth: usize) -> Result<Value, String> {
        self.items += 1;
        if depth > MAX_DEPTH || self.items > MAX_ITEMS {
            return Err(invalid());
        }
        Ok(match self.byte()? {
            0 => Value::Integer(i64::from_le_bytes(self.number()?)),
            1 => Value::Real(f64::from_bits(u64::from_le_bytes(self.number()?))),
            2 => Value::Character(
                char::from_u32(u32::from_le_bytes(self.number()?)).ok_or_else(invalid)?,
            ),
            3 => Value::String(self.text()?),
            4 => Value::Boolean(match self.byte()? {
                0 => false,
                1 => true,
                _ => return Err(invalid()),
            }),
            5 => Value::Date(match self.byte()? {
                0 => None,
                1 => {
                    let year = u16::from_le_bytes(self.number()?);
                    let month = self.byte()?;
                    let day = self.byte()?;
                    let days = match month {
                        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                        4 | 6 | 9 | 11 => 30,
                        2 if year % 400 == 0 || year % 4 == 0 && year % 100 != 0 => 29,
                        2 => 28,
                        _ => return Err(invalid()),
                    };
                    if year == 0 || day == 0 || day > days {
                        return Err(invalid());
                    }
                    Some(CalendarDate { year, month, day })
                }
                _ => return Err(invalid()),
            }),
            6 => {
                let type_name = self.text()?;
                let member = self.text()?;
                let ordinal = self.count()?;
                let count = self.count()?;
                let mut members = Vec::new();
                for _ in 0..count {
                    members.push(self.text()?);
                }
                if members.get(ordinal) != Some(&member) {
                    return Err(invalid());
                }
                Value::Enumeration {
                    type_name,
                    member,
                    ordinal,
                    members,
                }
            }
            7 => {
                let count = self.count()?;
                let mut bounds = Vec::new();
                for _ in 0..count {
                    let low = i64::from_le_bytes(self.number()?);
                    let high = i64::from_le_bytes(self.number()?);
                    if high < low {
                        return Err(invalid());
                    }
                    bounds.push((low, high));
                }
                let count = self.count()?;
                let expected = bounds
                    .iter()
                    .try_fold(1_u64, |size, (low, high)| {
                        let width = i128::from(*high) - i128::from(*low) + 1;
                        size.checked_mul(u64::try_from(width).ok()?)
                    })
                    .ok_or_else(invalid)?;
                if bounds.is_empty() || expected != count as u64 {
                    return Err(invalid());
                }
                let mut values = Vec::new();
                for _ in 0..count {
                    values.push(self.value(depth + 1)?);
                }
                Value::Array { bounds, values }
            }
            8 => {
                let type_name = self.text()?;
                let count = self.count()?;
                let mut fields = Vec::new();
                for _ in 0..count {
                    fields.push((self.text()?, self.value(depth + 1)?));
                }
                Value::Record { type_name, fields }
            }
            9 => {
                let type_name = self.text()?;
                let element_type = Box::new(self.value(depth + 1)?);
                let count = self.count()?;
                let mut values = Vec::new();
                for _ in 0..count {
                    values.push(self.value(depth + 1)?);
                }
                Value::Set {
                    type_name,
                    element_type,
                    values,
                }
            }
            _ => return Err(invalid()),
        })
    }
}

fn decode(bytes: &[u8]) -> Result<BTreeMap<u64, Value>, String> {
    let mut input = Decoder { bytes, items: 0 };
    if input.take(MAGIC.len())? != MAGIC {
        return Err(invalid());
    }
    let count = input.count()?;
    if count as u64 > MAX_RECORDS {
        return Err(invalid());
    }
    let mut values = BTreeMap::new();
    for _ in 0..count {
        let address = u64::from_le_bytes(input.number()?);
        let value = input.value(0)?;
        if !(1..=MAX_RECORDS).contains(&address)
            || !matches!(value, Value::Record { .. })
            || values.insert(address, value).is_some()
        {
            return Err(invalid());
        }
    }
    if !input.bytes.is_empty() {
        return Err(invalid());
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "potoo-records-{}-{}",
                std::process::id(),
                NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn record(number: i64) -> Value {
        Value::Record {
            type_name: "student".to_owned(),
            fields: vec![
                ("number".to_owned(), Value::Integer(number)),
                ("name".to_owned(), Value::String("ação".to_owned())),
                ("active".to_owned(), Value::Boolean(true)),
            ],
        }
    }

    #[test]
    fn seek_write_read_and_reopen_preserve_records() {
        let directory = Directory::new();
        let path = directory.0.join("students.dat");
        let mut records = Records::open(path.clone()).unwrap();
        assert!(records.read().is_err());
        records.seek(3).unwrap();
        records.write(&path, &record(3)).unwrap();
        records.seek(1).unwrap();
        records.write(&path, &record(1)).unwrap();
        let mut reopened = Records::open(path).unwrap();
        assert_eq!(reopened.read().unwrap(), record(1));
        assert!(reopened.read().is_err());
        reopened.seek(3).unwrap();
        assert_eq!(reopened.read().unwrap(), record(3));
    }

    #[test]
    fn rejects_text_corruption_invalid_values_and_external_changes() {
        let directory = Directory::new();
        let path = directory.0.join("data");
        fs::write(&path, b"ordinary text").unwrap();
        assert!(Records::open(path.clone()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"ordinary text");
        fs::remove_file(&path).unwrap();
        let mut records = Records::open(path.clone()).unwrap();
        assert!(records.seek(0).is_err());
        assert!(records.seek(MAX_RECORDS as i64 + 1).is_err());
        assert!(records.write(&path, &Value::Integer(1)).is_err());
        let bad = Value::Record {
            type_name: "bad".to_owned(),
            fields: vec![(
                "pointer".to_owned(),
                Value::Pointer {
                    type_name: "p".to_owned(),
                    target_type: "integer".to_owned(),
                    address: Some(1),
                },
            )],
        };
        assert!(records.write(&path, &bad).is_err());
        assert!(!path.exists());
        records.write(&path, &record(1)).unwrap();
        fs::write(&path, b"external text").unwrap();
        assert!(records.write(&path, &record(2)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external text");
        assert!(Records::open(path).is_err());
    }

    #[test]
    fn rejects_oversized_and_truncated_files() {
        let directory = Directory::new();
        let path = directory.0.join("data");
        fs::write(&path, vec![0; MAX_FILE_BYTES as usize + 1]).unwrap();
        assert!(Records::open(path.clone()).is_err());
        fs::write(&path, MAGIC).unwrap();
        assert!(Records::open(path).is_err());
        let mut values = BTreeMap::new();
        values.insert(
            1,
            Value::Record {
                type_name: "large".to_owned(),
                fields: vec![("text".to_owned(), Value::String("x".repeat(MAX_ITEMS + 1)))],
            },
        );
        assert!(encode(&values).is_err());
    }
}
