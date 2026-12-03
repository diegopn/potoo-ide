use super::*;
use super::{persistence::*, project::*};

impl MainWindow {
    pub(super) fn active_document(&self) -> Option<&SourceDocument> {
        self.documents
            .iter()
            .find(|document| Some(document.id) == self.active_document_id)
    }

    pub(super) fn create_document(
        &mut self,
        path: Option<PathBuf>,
        name: String,
        language: Language,
        contents: String,
        saved_contents: String,
    ) -> u64 {
        let id = self.next_document_id;
        self.next_document_id += 1;
        self.documents.push(SourceDocument {
            id,
            path,
            name,
            language,
            contents,
            saved_contents,
            revision: 0,
            diagnostics: None,
            runtime_diagnostics: Arc::from([]),
        });
        self.active_document_id = Some(id);
        id
    }

    pub(super) fn open_document(
        &mut self,
        path: PathBuf,
        language_override: Option<Language>,
        sender: ComponentSender<Self>,
    ) {
        if language_override.is_none()
            && path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        {
            let sender_for_confirmation = sender.clone();
            let path_for_confirmation = path.clone();
            show_potoo_confirmation(
                &self.window,
                self.ui_language,
                self.dark,
                "Abrir arquivo Mapler",
                "Deseja abrir este arquivo .txt como Mapler?",
                "A IDE original do Mapler usa .txt. O Potoo usa .mapler; arquivos .txt só são abertos como Mapler após esta confirmação.",
                vec!["Cancelar", "Abrir como Mapler"],
                Some(1),
                None,
                move |response| {
                    if response == 1 {
                        sender_for_confirmation
                            .input(MainWindowMsg::OpenMaplerText(path_for_confirmation.clone()));
                    }
                },
            );
            return;
        }
        let standalone = self
            .project_root
            .as_ref()
            .map_or(true, |root| !path.starts_with(root));
        if let Some(document) = self
            .documents
            .iter()
            .find(|doc| doc.path.as_ref() == Some(&path))
        {
            self.active_document_id = Some(document.id);
            self.start_page_visible = false;
            return;
        }
        if language_override.is_none() && Language::from_path(&path).is_none() {
            self.output_status = self
                .text("O editor reconhece arquivos das linguagens suportadas; arquivos .txt só são abertos como Mapler após confirmação.")
                .to_string();
            return;
        }
        let project_generation = self.project_generation;
        self.output_status = self.text("Abrindo arquivo…").to_string();
        std::thread::spawn(move || {
            let result = fs::read_to_string(&path).map_err(|error| error.to_string());
            sender.input(MainWindowMsg::DocumentReadCompleted {
                project_generation,
                path,
                language_override,
                standalone,
                result,
            });
        });
    }

    pub(super) fn finish_document_read(
        &mut self,
        project_generation: u64,
        path: PathBuf,
        language_override: Option<Language>,
        standalone: bool,
        result: Result<String, String>,
        sender: ComponentSender<Self>,
    ) {
        if project_generation != self.project_generation {
            return;
        }
        if let Some(document) = self
            .documents
            .iter()
            .find(|document| document.path.as_ref() == Some(&path))
        {
            self.active_document_id = Some(document.id);
            self.start_page_visible = false;
            return;
        }
        let contents = match result {
            Ok(contents) => contents,
            Err(error) => {
                self.output_status =
                    format!("{}: {error}", self.text("Não foi possível abrir o arquivo"));
                return;
            }
        };
        if self.project_root.is_none()
            && let Some(root) = path.parent().map(Path::to_path_buf)
        {
            self.project_name = root
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| root.display().to_string());
            self.project_root = Some(root.clone());
            self.schedule_project_scan(root, false, sender);
        }
        let Some(language) = language_override.or_else(|| Language::from_path(&path)) else {
            return;
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        self.create_document(
            Some(path.clone()),
            name,
            language,
            contents.clone(),
            contents,
        );
        self.start_page_visible = false;
        if standalone {
            self.remember_recent(path);
        }
        self.output_status = self.text("Arquivo aberto").to_string();
    }

    pub(super) fn save_document(
        &mut self,
        id: u64,
        path: PathBuf,
        sender: ComponentSender<Self>,
    ) -> bool {
        let Some(index) = self.documents.iter().position(|doc| doc.id == id) else {
            return false;
        };
        let (path, language) =
            match supported_save_path(path, self.documents[index].language, self.ui_language) {
                Ok(path) => path,
                Err(error) => {
                    self.output_status = error;
                    return false;
                }
            };
        if self.documents[index].language == Language::Mapler
            && self.documents[index].path.as_ref().is_some_and(|source| {
                source != &path
                    && source
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
                    && path.exists()
            })
        {
            self.output_status = self
                .text("Já existe um arquivo neste caminho; escolha outro nome em Salvar como.")
                .to_string();
            return false;
        }
        let standalone = self
            .project_root
            .as_ref()
            .map_or(true, |root| !path.starts_with(root));
        match atomic_write(&path, self.documents[index].contents.as_bytes()) {
            Ok(()) => {
                let language_changed = {
                    let document = &mut self.documents[index];
                    document.path = Some(path.clone());
                    let language_changed = document.language != language;
                    document.language = language;
                    document.name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    document.saved_contents.clone_from(&document.contents);
                    if language_changed {
                        document.revision = document.revision.wrapping_add(1);
                        document.diagnostics = None;
                        document.runtime_diagnostics = Arc::from([]);
                    }
                    let source_name = document.name.clone();
                    let source_path = document.path.clone();
                    let static_diagnostics = document
                        .diagnostics
                        .as_mut()
                        .map(Arc::make_mut)
                        .into_iter()
                        .flatten();
                    let runtime_diagnostics =
                        Arc::make_mut(&mut document.runtime_diagnostics).iter_mut();
                    for diagnostic in static_diagnostics.chain(runtime_diagnostics) {
                        diagnostic.source_name.clone_from(&source_name);
                        diagnostic.source_path.clone_from(&source_path);
                        diagnostic.language = language;
                    }
                    language_changed
                };
                if language_changed && self.execution_diagnostics_document_id == Some(id) {
                    self.clear_execution_diagnostics();
                }
                if self.project_root.is_none() {
                    self.project_root = path.parent().map(Path::to_path_buf);
                    if let Some(root) = &self.project_root {
                        self.project_name = root
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| root.display().to_string());
                    }
                }
                if let Some(root) = self.project_root.clone() {
                    self.refresh_project_scan(root, sender);
                }
                if standalone {
                    self.remember_recent(path.clone());
                }
                self.output_status = self.text("Arquivo salvo").to_string();
                true
            }
            Err(error) => {
                self.output_status = format!(
                    "{}: {error}",
                    self.text("Não foi possível salvar o arquivo")
                );
                false
            }
        }
    }

    pub(super) fn close_document(&mut self, id: u64) {
        let Some(index) = self.documents.iter().position(|document| document.id == id) else {
            return;
        };
        self.analysis_source_snapshot = None;
        self.documents.remove(index);
        if self.active_document_id == Some(id) {
            self.active_document_id = self
                .documents
                .get(index)
                .or_else(|| {
                    index
                        .checked_sub(1)
                        .and_then(|previous| self.documents.get(previous))
                })
                .map(|document| document.id);
        }
    }

    pub(super) fn request_save(&mut self, sender: ComponentSender<Self>) {
        match self
            .active_document()
            .map(|document| (document.id, document.path.clone()))
        {
            Some((id, Some(path))) => {
                self.save_document(id, path, sender);
            }
            Some((id, _)) => self.pending_save_as_id = Some(id),
            None => {
                self.output_status = self
                    .text("Crie ou abra um arquivo antes de salvar.")
                    .to_string();
            }
        }
    }
}
