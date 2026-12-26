use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::features::execution::{
    ExecutionDiagnostic, MAX_FILE_BYTES, STOP_SENTINEL, open_regular_read,
};
use crate::features::source::{SourceTokenKind, token_text, tokenize};

use super::syntax_analysis::lexer::CONFIG;

const MAX_PROJECT_FILES: usize = 256;
const MAX_PROJECT_BYTES: usize = 8 * 1024 * 1024;
const MAX_DIRECTORIES: usize = 1024;
const MAX_DEPTH: usize = 16;
const MAX_ENTRIES: usize = 16_384;
const MAX_PREFIX_BYTES: u64 = 64 * 1024;

pub(super) struct FunctionSource {
    pub(super) path: PathBuf,
    pub(super) text: String,
}

pub(super) fn load(
    root: Option<&Path>,
    document: Option<&Path>,
    cancelled: &mut dyn FnMut() -> bool,
) -> Result<Vec<FunctionSource>, String> {
    let (Some(root), Some(document)) = (root, document) else {
        return Ok(Vec::new());
    };
    let root =
        fs::canonicalize(root).map_err(|_| "Não foi possível acessar o projeto.".to_owned())?;
    let document_path = fs::canonicalize(document).or_else(|error| {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(error);
        }
        let parent = document.parent().ok_or(error)?;
        let name = document.file_name().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "Caminho inválido.")
        })?;
        Ok(fs::canonicalize(parent)?.join(name))
    });
    let document = match document_path {
        Ok(path) if path.starts_with(&root) => path,
        _ => return Ok(Vec::new()),
    };
    let mut scan = Scan {
        root: &root,
        document: &document,
        cancelled,
        files: 0,
        directories: 0,
        entries: 0,
        bytes: 0,
        sources: Vec::new(),
    };
    scan.directory(&root, 0)?;
    scan.sources.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(scan.sources)
}

struct Scan<'a> {
    root: &'a Path,
    document: &'a Path,
    cancelled: &'a mut dyn FnMut() -> bool,
    files: usize,
    directories: usize,
    entries: usize,
    bytes: usize,
    sources: Vec<FunctionSource>,
}

impl Scan<'_> {
    fn directory(&mut self, directory: &Path, depth: usize) -> Result<(), String> {
        if (self.cancelled)() {
            return Err(STOP_SENTINEL.to_owned());
        }
        self.directories += 1;
        if depth > MAX_DEPTH || self.directories > MAX_DIRECTORIES {
            return Err("O projeto excede o limite de pastas para composição.".to_owned());
        }
        let entries = fs::read_dir(directory)
            .map_err(|_| "Não foi possível examinar as pastas do projeto.".to_owned())?;
        let mut collected = Vec::new();
        for entry in entries {
            if (self.cancelled)() {
                return Err(STOP_SENTINEL.to_owned());
            }
            self.entries += 1;
            if self.entries > MAX_ENTRIES {
                return Err("O projeto excede o limite de itens para composição.".to_owned());
            }
            collected.push(
                entry.map_err(|_| "Não foi possível examinar as pastas do projeto.".to_owned())?,
            );
        }
        let mut entries = collected;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            if (self.cancelled)() {
                return Err(STOP_SENTINEL.to_owned());
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || matches!(name.as_ref(), "target" | "node_modules") {
                continue;
            }
            let kind = entry
                .file_type()
                .map_err(|_| "Não foi possível examinar um item do projeto.".to_owned())?;
            // Never follow symbolic links during discovery.
            if kind.is_dir() {
                self.directory(&entry.path(), depth + 1)?;
            } else if kind.is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("gpt"))
            {
                let path = fs::canonicalize(entry.path())
                    .map_err(|_| "Um arquivo do projeto não está mais disponível.".to_owned())?;
                if !path.starts_with(self.root) {
                    return Err("Um arquivo está fora do projeto.".to_owned());
                }
                if path == self.document {
                    continue;
                }
                self.file(&path)?;
            }
        }
        Ok(())
    }

    fn file(&mut self, path: &Path) -> Result<(), String> {
        let relative = path
            .strip_prefix(self.root)
            .map_err(|_| "Um arquivo está fora do projeto.".to_owned())?;
        let mut file = open_regular_read(path)
            .map_err(|_| format!("Não foi possível abrir {}.", relative.display()))?;
        let mut bytes = Vec::new();
        (&mut file)
            .take(MAX_PREFIX_BYTES)
            .read_to_end(&mut bytes)
            .map_err(|_| format!("Não foi possível ler {}.", relative.display()))?;
        // Independent programs do not participate in the composition. Inspect
        // their prefix before applying library size and encoding constraints.
        let prefix = String::from_utf8_lossy(&bytes);
        let tokens = tokenize(&prefix, &CONFIG);
        let first = tokens
            .iter()
            .find(|token| token.kind != SourceTokenKind::Newline);
        if first.and_then(|token| token_text(&prefix, token)) != Some("função") {
            return Ok(());
        }
        self.files += 1;
        if self.files > MAX_PROJECT_FILES {
            return Err("O projeto excede o limite de arquivos GPT.".to_owned());
        }
        file.take(MAX_FILE_BYTES + 1 - bytes.len() as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| format!("Não foi possível ler {}.", relative.display()))?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(format!(
                "{} excede o limite de tamanho.",
                relative.display()
            ));
        }
        self.bytes += bytes.len();
        if self.bytes > MAX_PROJECT_BYTES {
            return Err("O projeto excede o limite de tamanho para composição.".to_owned());
        }
        let text = String::from_utf8(bytes)
            .map_err(|_| format!("{} não contém texto UTF-8 válido.", relative.display()))?;
        self.sources.push(FunctionSource {
            path: relative.to_owned(),
            text,
        });
        Ok(())
    }
}

pub(super) fn source_diagnostic(
    diagnostic: potoo_gportugol_interpreter::Diagnostic,
    sources: &[FunctionSource],
) -> ExecutionDiagnostic {
    use potoo_gportugol_interpreter::DiagnosticKind;
    let kind = match diagnostic.kind {
        DiagnosticKind::Lexical => crate::features::execution::DiagnosticKind::Lexical,
        DiagnosticKind::Syntax => crate::features::execution::DiagnosticKind::Syntax,
        DiagnosticKind::Type => crate::features::execution::DiagnosticKind::Type,
        DiagnosticKind::Runtime => crate::features::execution::DiagnosticKind::Runtime,
    };
    let location = (diagnostic.span.start.line, diagnostic.span.start.column);
    let label = diagnostic
        .message
        .strip_prefix("source ")
        .and_then(|message| message.split_once(": "))
        .and_then(|(index, message)| index.parse::<usize>().ok().map(|index| (index, message)));
    match label {
        Some((1, message)) => ExecutionDiagnostic {
            kind,
            message: message.to_owned(),
            location: Some(location),
        },
        Some((index, message)) if index >= 2 && index - 2 < sources.len() => {
            let path = &sources[index - 2].path;
            ExecutionDiagnostic {
                kind,
                message: format!(
                    "{}:{}:{}: {message}",
                    path.display(),
                    location.0,
                    location.1
                ),
                // The editor currently associates locations with the active document.
                location: None,
            }
        }
        _ => ExecutionDiagnostic {
            kind,
            message: diagnostic.message,
            location: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Project(PathBuf);

    impl Project {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "potoo-gpt-project-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Default)]
    struct Output(String);

    impl potoo_gportugol_interpreter::RuntimeIo for Output {
        fn write(&mut self, text: &str) {
            self.0.push_str(text);
        }

        fn read_line(
            &mut self,
            _: &potoo_gportugol_interpreter::InputPrompt,
        ) -> Result<String, String> {
            Err("Entrada indisponível.".to_owned())
        }
    }

    #[test]
    fn composes_functions_without_including_other_algorithms() {
        let project = Project::new();
        let main = "algoritmo principal; início imprima(soma(2, 3) + dobro(4)); fim";
        let document = project.write("principal.gpt", main);
        project.write(
            "funcoes/soma.gpt",
            "função soma(a: inteiro, b: inteiro): inteiro início retorne a + b; fim",
        );
        project.write(
            "dobro.gpt",
            "\u{feff}função dobro(a: inteiro): inteiro início retorne a * 2; fim",
        );
        project.write("outro.gpt", "algoritmo outro; início imprima(999); fim");
        let files = load(Some(&project.0), Some(&document), &mut || false).unwrap();
        assert_eq!(files.len(), 2);
        let sources = files
            .iter()
            .map(|file| file.text.as_str())
            .collect::<Vec<_>>();
        let mut output = Output::default();
        potoo_gportugol_interpreter::execute_with_sources(main, &sources, &mut output).unwrap();
        assert_eq!(output.0, "13\n");
    }

    #[test]
    fn independent_large_or_non_utf8_programs_do_not_block_composition() {
        let project = Project::new();
        let document = project.write("principal.gpt", "algoritmo principal; início fim");
        let mut independent = b"algoritmo outro;".to_vec();
        independent.resize(MAX_FILE_BYTES as usize + 10, 0xff);
        fs::write(project.0.join("outro.gpt"), independent).unwrap();
        project.write(
            "funcao.gpt",
            "função valor(): inteiro início retorne 1; fim",
        );
        let files = load(Some(&project.0), Some(&document), &mut || false).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, Path::new("funcao.gpt"));
    }

    #[test]
    fn duplicates_and_missing_functions_are_reported() {
        let project = Project::new();
        let main = "algoritmo principal; início imprima(valor()); fim";
        let document = project.write("principal.gpt", main);
        let missing =
            potoo_gportugol_interpreter::execute(main, &mut Output::default()).unwrap_err();
        assert_eq!(
            missing[0].kind,
            potoo_gportugol_interpreter::DiagnosticKind::Type
        );
        let function = "função valor(): inteiro início retorne 1; fim";
        project.write("a.gpt", function);
        project.write("b.gpt", function);
        let files = load(Some(&project.0), Some(&document), &mut || false).unwrap();
        let sources = files
            .iter()
            .map(|file| file.text.as_str())
            .collect::<Vec<_>>();
        let errors = potoo_gportugol_interpreter::execute_with_sources(
            main,
            &sources,
            &mut Output::default(),
        )
        .unwrap_err();
        let mapped = source_diagnostic(errors.into_iter().next().unwrap(), &files);
        assert!(mapped.message.contains("b.gpt:"), "{mapped:?}");
        assert_eq!(mapped.location, None);
    }

    #[test]
    fn external_errors_keep_their_own_file_and_local_coordinates() {
        let project = Project::new();
        let main = "algoritmo principal; início fim";
        let document = project.write("principal.gpt", main);
        project.write(
            "funcoes.gpt",
            "função valor(): inteiro início\n retorne desconhecido;\nfim",
        );
        let files = load(Some(&project.0), Some(&document), &mut || false).unwrap();
        let sources = files
            .iter()
            .map(|file| file.text.as_str())
            .collect::<Vec<_>>();
        let errors = potoo_gportugol_interpreter::execute_with_sources(
            main,
            &sources,
            &mut Output::default(),
        )
        .unwrap_err();
        struct DebugInvalid;
        impl potoo_gportugol_interpreter::RuntimeIo for DebugInvalid {
            fn write(&mut self, _: &str) {
                panic!("Invalid programs must not execute");
            }

            fn read_line(
                &mut self,
                _: &potoo_gportugol_interpreter::InputPrompt,
            ) -> Result<String, String> {
                panic!("Invalid programs must not request input");
            }

            fn is_debugging(&self) -> bool {
                true
            }

            fn on_execution_event(
                &mut self,
                _: &potoo_gportugol_interpreter::ExecutionEvent,
            ) -> Result<potoo_gportugol_interpreter::ControlAction, String> {
                panic!("Invalid programs must not pause");
            }
        }
        let debug_errors =
            potoo_gportugol_interpreter::execute_with_sources(main, &sources, &mut DebugInvalid)
                .unwrap_err();
        assert_eq!(errors, debug_errors);
        let mapped = source_diagnostic(errors.into_iter().next().unwrap(), &files);
        assert!(mapped.message.starts_with("funcoes.gpt:2:"), "{mapped:?}");
        assert_eq!(mapped.location, None);
    }

    #[test]
    fn cancellation_and_missing_project_do_not_read_sources() {
        let project = Project::new();
        let document = project.write("principal.gpt", "algoritmo principal; início fim");
        assert_eq!(
            load(Some(&project.0), Some(&document), &mut || true)
                .err()
                .unwrap(),
            STOP_SENTINEL
        );
        assert!(
            load(Some(&project.0), None, &mut || false)
                .unwrap()
                .is_empty()
        );
        assert!(
            load(
                Some(&project.0),
                Some(&project.0.join("ausente.gpt")),
                &mut || false
            )
            .unwrap()
            .is_empty()
        );
        project.write(
            "funcoes.gpt",
            "função valor(): inteiro início retorne 1; fim",
        );
        let mut checks = 0;
        let cancelled = load(Some(&project.0), Some(&document), &mut || {
            checks += 1;
            checks >= 3
        });
        assert_eq!(cancelled.err().unwrap(), STOP_SENTINEL);
    }

    #[test]
    fn runtime_uses_the_active_snapshot_and_maps_debugging() {
        use crate::features::execution::{ControlAction, ExecutionEvent, WorkerIo};
        use std::sync::mpsc;

        let project = Project::new();
        let document = project.write("principal.gpt", "algoritmo antigo; início fim");
        let first =
            "\u{feff}// ação\r\nfunção valor(): inteiro início\r\n  retorne outro();\r\nfim";
        let second = "\u{feff}// ação\r\nfunção outro(): inteiro início\r\n  retorne 7;\r\nfim";
        project.write("a.gpt", first);
        project.write("b.gpt", second);
        let main = "algoritmo novo;\r\nvariáveis total: inteiro; fim-variáveis\r\ninício\r\n  total := 7; imprima(\"á\"); imprima(valor());\r\nfim";

        let run = |main: &'static str, debugging: bool, auxiliary_action: ControlAction| {
            let (events, received) = mpsc::sync_channel(32);
            let (control, control_rx) = mpsc::channel();
            let (_input, input) = mpsc::channel();
            let root = project.0.clone();
            let document = document.clone();
            let worker = std::thread::spawn(move || {
                let mut io = WorkerIo {
                    events,
                    input,
                    control: control_rx,
                    pending_action: None,
                    debugging,
                    project_root: Some(root),
                    document_path: Some(document),
                    robot_world: crate::features::robot::RobotWorld::default(),
                    cancellable: gtk::gio::Cancellable::new(),
                    output_bytes: 0,
                    output_pending: String::new(),
                    output_truncated: false,
                    stopped: false,
                };
                let result = super::super::runtime::execute(main, &mut io);
                io.flush_output();
                result
            });
            let mut output = String::new();
            let mut pauses = Vec::new();
            for event in received {
                match event {
                    ExecutionEvent::Output(text) => output.push_str(&text),
                    ExecutionEvent::Debugger(snapshot) => {
                        if pauses.is_empty() && auxiliary_action == ControlAction::Step {
                            project
                                .write("b.gpt", "função outro(): inteiro início retorne 99; fim");
                        }
                        let auxiliary = snapshot.source.is_some();
                        let action = if auxiliary {
                            auxiliary_action
                        } else {
                            ControlAction::Step
                        };
                        pauses.push(snapshot);
                        control.send(action).unwrap();
                    }
                    _ => {}
                }
            }
            worker.join().unwrap().unwrap();
            project.write("b.gpt", second);
            (output, pauses)
        };

        let (normal, _) = run(main, false, ControlAction::Step);
        let (debugged, pauses) = run(main, true, ControlAction::Step);
        assert_eq!(normal, "á\n7\n");
        assert_eq!(debugged, normal);
        let value = |index: usize| {
            pauses[index]
                .variables
                .iter()
                .find(|(name, _)| name == "total")
                .unwrap()
                .1
                .as_str()
        };
        assert_eq!(value(0), "0");
        assert_eq!(value(1), "7");
        let external = pauses
            .iter()
            .filter_map(|pause| pause.source.as_ref().map(|source| (pause, source)))
            .collect::<Vec<_>>();
        assert_eq!(external.len(), 2, "{pauses:?}");
        assert_eq!(external[0].1.path, Path::new("a.gpt"));
        assert_eq!(external[1].1.path, Path::new("b.gpt"));
        assert_eq!((external[0].0.line, external[0].0.column), (3, 3));
        assert_eq!((external[1].0.line, external[1].0.column), (3, 3));
        assert_eq!(&*external[0].1.text, first);
        assert_eq!(&*external[1].1.text, second);

        let (continued, pauses) = run(main, true, ControlAction::Continue);
        assert_eq!(continued, normal);
        assert_eq!(
            pauses.iter().filter(|pause| pause.source.is_some()).count(),
            1
        );

        let (stopped, pauses) = run(main, true, ControlAction::Stop);
        assert_eq!(stopped, "á\n");
        assert!(pauses.last().unwrap().source.is_some());

        let edited = "algoritmo editado; início imprima(valor() + 1); fim";
        assert_eq!(run(edited, false, ControlAction::Step).0, "8\n");
        assert_eq!(run(edited, true, ControlAction::Step).0, "8\n");
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_links_outside_the_project() {
        let project = Project::new();
        let outside = Project::new();
        let document = project.write("principal.gpt", "algoritmo principal; início fim");
        let target = outside.write(
            "externo.gpt",
            "função externo(): inteiro início retorne 1; fim",
        );
        std::os::unix::fs::symlink(target, project.0.join("link.gpt")).unwrap();
        assert!(
            load(Some(&project.0), Some(&document), &mut || false)
                .unwrap()
                .is_empty()
        );
    }
}
