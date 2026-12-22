use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Read, Take, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use cambridge::{FileMode, Host};
use potoo_cambridge_pseudocode_interpreter as cambridge;

use crate::features::execution::{
    DiagnosticKind, ExecutionDiagnostic, InputPrompt, MAX_FILE_BYTES, STOP_SENTINEL, WorkerIo,
};

enum OpenFile {
    Read(BufReader<Take<File>>),
    Write(BufWriter<File>, u64),
}

struct CambridgeHost<'a> {
    io: &'a mut WorkerIo,
    random_state: u64,
    files: HashMap<String, OpenFile>,
}

impl CambridgeHost<'_> {
    fn poll_stop(&mut self) -> Result<(), String> {
        if self.io.poll_stop() {
            self.io.stopped = true;
            return Err(STOP_SENTINEL.to_owned());
        }
        Ok(())
    }
}

impl Host for CambridgeHost<'_> {
    fn input(&mut self) -> Result<String, String> {
        self.poll_stop()?;
        self.io.send_input_prompt(InputPrompt {
            variable_name: None,
            data_type: None,
            immediate_character: false,
        })
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.poll_stop()?;
        self.io.write_limited(&format!("{text}\n"));
        Ok(())
    }

    fn random(&mut self, upper_exclusive: f64) -> Result<f64, String> {
        self.poll_stop()?;
        self.random_state ^= self.random_state << 13;
        self.random_state ^= self.random_state >> 7;
        self.random_state ^= self.random_state << 17;
        let unit = (self.random_state >> 11) as f64 / ((1_u64 << 53) as f64);
        Ok(unit * upper_exclusive)
    }

    fn open_file(&mut self, path: &str, mode: FileMode) -> Result<(), String> {
        self.poll_stop()?;
        if self.files.contains_key(path) {
            return Err(format!("O arquivo {path} já está aberto."));
        }
        let resolved = self.io.safe_data_path(path)?;
        let metadata = match std::fs::metadata(&resolved) {
            Ok(metadata) if !metadata.is_file() => {
                return Err("O arquivo de dados precisa ser um arquivo regular.".to_owned());
            }
            Ok(metadata) if metadata.len() > MAX_FILE_BYTES => {
                return Err("O arquivo de dados excede o limite de 1 MiB.".to_owned());
            }
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.to_string()),
        };
        let file = match mode {
            FileMode::Read => OpenFile::Read(BufReader::new(
                File::open(&resolved)
                    .map_err(|error| error.to_string())?
                    .take(MAX_FILE_BYTES),
            )),
            FileMode::Write => OpenFile::Write(
                BufWriter::new(File::create(&resolved).map_err(|error| error.to_string())?),
                0,
            ),
            FileMode::Append => OpenFile::Write(
                BufWriter::new(
                    OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&resolved)
                        .map_err(|error| error.to_string())?,
                ),
                metadata.map_or(0, |metadata| metadata.len()),
            ),
            FileMode::Random => {
                return Err("O acesso a registros aleatórios não está disponível.".to_owned());
            }
        };
        self.files.insert(path.to_owned(), file);
        Ok(())
    }

    fn read_file_line(&mut self, path: &str) -> Result<Option<String>, String> {
        self.poll_stop()?;
        let Some(OpenFile::Read(reader)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para leitura.".to_owned());
        };
        let mut line = String::new();
        if reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Ok(None);
        }
        if line.ends_with('\n') {
            line.pop();
        }
        if line.ends_with('\r') {
            line.pop();
        }
        Ok(Some(line))
    }

    fn write_file_line(&mut self, path: &str, line: &str) -> Result<(), String> {
        self.poll_stop()?;
        let Some(OpenFile::Write(writer, size)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para escrita.".to_owned());
        };
        let next_size = size.saturating_add(line.len() as u64).saturating_add(1);
        if next_size > MAX_FILE_BYTES {
            return Err("O arquivo de dados excede o limite de 1 MiB.".to_owned());
        }
        writeln!(writer, "{line}").map_err(|error| error.to_string())?;
        *size = next_size;
        Ok(())
    }

    fn file_eof(&mut self, path: &str) -> Result<bool, String> {
        self.poll_stop()?;
        let Some(OpenFile::Read(reader)) = self.files.get_mut(path) else {
            return Err("O arquivo não está aberto para leitura.".to_owned());
        };
        reader
            .fill_buf()
            .map(|buffer| buffer.is_empty())
            .map_err(|error| error.to_string())
    }

    fn close_file(&mut self, path: &str) -> Result<(), String> {
        let Some(file) = self.files.remove(path) else {
            return Err("O arquivo não está aberto.".to_owned());
        };
        match file {
            OpenFile::Write(mut writer, _) => writer.flush().map_err(|error| error.to_string()),
            OpenFile::Read(_) => Ok(()),
        }
    }
}

pub(crate) fn execute(source: &str, io: &mut WorkerIo) -> Result<(), Vec<ExecutionDiagnostic>> {
    let program = cambridge::parse(source, super::EDITION)
        .map_err(|diagnostics| convert(diagnostics, DiagnosticKind::Syntax))?;
    cambridge::check(&program).map_err(|diagnostics| convert(diagnostics, DiagnosticKind::Type))?;
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(1)
        | 1;
    let mut interpreter = cambridge::Interpreter::new(CambridgeHost {
        io,
        random_state: seed,
        files: HashMap::new(),
    });
    let result = interpreter.run_owned(program).map(|_| ());
    drop(interpreter);
    result.map_err(|error| {
        if error.message == STOP_SENTINEL {
            io.stopped = true;
        }
        vec![ExecutionDiagnostic {
            kind: DiagnosticKind::Runtime,
            message: error.message,
            line: 1,
            column: 1,
        }]
    })
}

fn convert(
    diagnostics: Vec<cambridge::Diagnostic>,
    kind: DiagnosticKind,
) -> Vec<ExecutionDiagnostic> {
    diagnostics
        .into_iter()
        .map(|diagnostic| ExecutionDiagnostic {
            kind,
            message: diagnostic.message,
            line: diagnostic.span.line,
            column: diagnostic.span.column,
        })
        .collect()
}
