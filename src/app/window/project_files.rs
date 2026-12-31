use super::project::*;
use super::*;

mod scan_worker;
pub(super) use scan_worker::ProjectScanWorker;

impl MainWindow {
    pub(super) fn schedule_project_scan(
        &mut self,
        root: PathBuf,
        load_project: bool,
        sender: ComponentSender<Self>,
    ) {
        if !load_project && self.project_load_pending {
            return;
        }
        self.project_scan_generation = self.project_scan_generation.wrapping_add(1).max(1);
        let scan_generation = self.project_scan_generation;
        let project_generation = self.project_generation;
        if load_project {
            self.project_load_pending = true;
        } else {
            self.project_refresh_needed = true;
        }
        self.project_scan_worker.submit(scan_worker::Request {
            project_generation,
            scan_generation,
            root,
            load_project,
            sender,
        });
    }

    pub(super) fn refresh_project_scan(&mut self, root: PathBuf, sender: ComponentSender<Self>) {
        if self.project_load_pending {
            self.project_refresh_needed = true;
            return;
        }
        self.schedule_project_scan(root, false, sender);
    }

    pub(super) fn load_project(
        &mut self,
        root: PathBuf,
        discard_changes_confirmed: bool,
        sender: ComponentSender<Self>,
    ) {
        self.project_generation = self.project_generation.wrapping_add(1).max(1);
        self.pending_project_scan = None;
        self.approved_project_switch = discard_changes_confirmed.then(|| root.clone());
        self.output_status = self.text("Abrindo pasta…").to_string();
        self.schedule_project_scan(root, true, sender);
    }

    pub(super) fn finish_project_scan(
        &mut self,
        project_generation: u64,
        scan_generation: u64,
        root: PathBuf,
        load_project: bool,
        result: Result<Vec<ProjectFile>, String>,
        sender: ComponentSender<Self>,
    ) {
        if !project_scan_is_current(
            self.project_generation,
            self.project_scan_generation,
            self.project_root.as_deref(),
            project_generation,
            scan_generation,
            &root,
            load_project,
        ) {
            return;
        }
        let refresh_after_load = if load_project {
            self.project_load_pending = false;
            std::mem::take(&mut self.project_refresh_needed)
        } else {
            self.project_refresh_needed = false;
            false
        };
        let files = match result {
            Ok(files) => files,
            Err(error) => {
                self.pending_project_scan = None;
                if load_project {
                    self.approved_project_switch = None;
                }
                let message = if load_project {
                    "Não foi possível abrir a pasta"
                } else {
                    "Não foi possível atualizar os arquivos do projeto"
                };
                self.output_status = format!("{}: {error}", self.text(message));
                if refresh_after_load && let Some(current_root) = self.project_root.clone() {
                    self.refresh_project_scan(current_root, sender);
                }
                return;
            }
        };
        if !load_project {
            self.project_files = files.into();
            return;
        }
        if self.documents.iter().any(SourceDocument::is_dirty)
            && self.approved_project_switch.as_deref() != Some(root.as_path())
        {
            self.pending_project = Some(root.clone());
            self.pending_project_scan = Some((root, files));
            self.project_refresh_needed = refresh_after_load;
            return;
        }
        self.approved_project_switch = None;
        self.apply_loaded_project(root.clone(), files, sender.clone());
        if refresh_after_load {
            self.refresh_project_scan(root, sender);
        }
    }

    pub(super) fn apply_loaded_project(
        &mut self,
        root: PathBuf,
        files: Vec<ProjectFile>,
        sender: ComponentSender<Self>,
    ) {
        self.project_name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        self.remember_recent(root.clone());
        self.project_root = Some(root);
        self.start_page_visible = false;
        self.project_files = files.into();
        self.analysis_source_snapshot = None;
        for document in &self.documents {
            crate::languages::integration::release_cached_analysis(document.language);
        }
        self.documents.clear();
        self.active_document_id = None;
        let root_file = self.project_root.as_ref().and_then(|root| {
            self.project_files
                .iter()
                .find(|file| {
                    !file.is_directory
                        && file.path.parent() == Some(root.as_path())
                        && Language::from_path(&file.path).is_some()
                })
                .map(|file| file.path.clone())
        });
        let first_source_file = root_file.or_else(|| {
            self.project_files
                .iter()
                .find(|file| !file.is_directory && Language::from_path(&file.path).is_some())
                .map(|file| file.path.clone())
        });
        if let Some(path) = first_source_file {
            self.open_document(path, None, sender);
        } else {
            self.output_status = self
                .text("Pasta aberta. Crie um arquivo em uma linguagem reconhecida para começar.")
                .to_string();
        }
    }

    pub(super) fn create_project_file(
        &mut self,
        name: String,
        template: ProjectTemplate,
        relative_folder: PathBuf,
        sender: ComponentSender<Self>,
    ) {
        let Some(root) = self.project_root.clone() else {
            self.output_status = self
                .text("Abra uma pasta de projeto antes de criar itens.")
                .to_string();
            return;
        };
        let folder = match resolve_project_directory(&root, &relative_folder, self.ui_language) {
            Ok(folder) => folder,
            Err(error) => {
                self.output_status = error;
                return;
            }
        };
        let (path, language) =
            match new_source_path(&folder, &name, template.language(), self.ui_language) {
                Ok(source) => source,
                Err(error) => {
                    self.output_status = error;
                    return;
                }
            };
        let contents = template.new_file_sample();

        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(contents.as_bytes()) {
                    let _ = fs::remove_file(&path);
                    self.output_status =
                        format!("{}: {error}", self.text("Não foi possível criar o arquivo"));
                    return;
                }
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.create_document(
                    Some(path.clone()),
                    name,
                    language,
                    contents.to_owned(),
                    None,
                );
                self.new_file_language = language;
                self.refresh_project_scan(root, sender);
                self.output_status = self.text("Novo arquivo criado").to_string();
                self.save_preferences();
            }
            Err(error) => {
                self.output_status = if error.kind() == std::io::ErrorKind::AlreadyExists {
                    self.text("Já existe um arquivo com esse nome.").to_string()
                } else {
                    format!("{}: {error}", self.text("Não foi possível criar o arquivo"))
                };
            }
        }
    }

    pub(super) fn create_project_folder(
        &mut self,
        name: String,
        relative_folder: PathBuf,
        sender: ComponentSender<Self>,
    ) {
        let Some(root) = self.project_root.clone() else {
            self.output_status = self
                .text("Abra uma pasta de projeto antes de criar itens.")
                .to_string();
            return;
        };
        let name = name.trim();
        if !is_valid_directory_name(name) {
            self.output_status = self.text("Digite um nome válido para a pasta.").to_string();
            return;
        }

        let folder = match resolve_project_directory(&root, &relative_folder, self.ui_language) {
            Ok(folder) => folder,
            Err(error) => {
                self.output_status = error;
                return;
            }
        };

        match fs::create_dir(folder.join(name)) {
            Ok(()) => {
                self.refresh_project_scan(root, sender);
                self.output_status = self.text("Pasta criada").to_string();
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                self.output_status = self.text("Já existe uma pasta com esse nome.").to_string();
            }
            Err(error) => {
                self.output_status =
                    format!("{}: {error}", self.text("Não foi possível criar a pasta"));
            }
        }
    }

    pub(super) fn validate_project_item(&self, path: &Path) -> Result<bool, String> {
        let unavailable = || {
            self.text("O item selecionado não está mais disponível.")
                .to_string()
        };
        let Some(root) = self.project_root.as_deref() else {
            return Err(unavailable());
        };
        let Some(item) = self.project_files.iter().find(|item| item.path == path) else {
            return Err(unavailable());
        };
        let root = fs::canonicalize(root).map_err(|_| unavailable())?;
        let item_path = fs::canonicalize(path).map_err(|_| unavailable())?;
        if item_path == root
            || !item_path.starts_with(&root)
            || item_path.is_dir() != item.is_directory
        {
            return Err(unavailable());
        }
        Ok(item.is_directory)
    }

    pub(super) fn rename_project_item(
        &mut self,
        path: PathBuf,
        name: String,
        sender: ComponentSender<Self>,
    ) {
        let is_directory = match self.validate_project_item(&path) {
            Ok(is_directory) => is_directory,
            Err(error) => {
                self.output_status = error;
                return;
            }
        };
        let name = match normalized_project_item_name(&path, &name, is_directory, self.ui_language)
        {
            Ok(name) => name,
            Err(error) => {
                self.output_status = error;
                return;
            }
        };
        let Some(parent) = path.parent() else {
            self.output_status = self
                .text("O item selecionado não está mais disponível.")
                .to_string();
            return;
        };
        let new_path = parent.join(name);
        if new_path == path {
            return;
        }
        if new_path.exists() && fs::canonicalize(&new_path).ok() != fs::canonicalize(&path).ok() {
            self.output_status = self.text("Já existe um item com esse nome.").to_string();
            return;
        }

        if let Err(error) = fs::rename(&path, &new_path) {
            self.output_status =
                format!("{}: {error}", self.text("Não foi possível renomear o item"));
            return;
        }

        let mut clear_execution_diagnostics = false;
        for document in &mut self.documents {
            let Some(document_path) = document.path.clone() else {
                continue;
            };
            let Ok(relative_path) = document_path.strip_prefix(&path) else {
                continue;
            };
            if document_path == path {
                document.name = new_path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| new_path.display().to_string());
                if let Some(language) = Language::from_path(&new_path) {
                    if document.language != language {
                        crate::languages::integration::release_cached_analysis(document.language);
                        document.revision = document.revision.wrapping_add(1);
                        document.diagnostics = None;
                        document.runtime_diagnostics = Arc::from([]);
                        clear_execution_diagnostics |=
                            self.execution_diagnostics_document_id == Some(document.id);
                    }
                    document.language = language;
                }
            }
            document.path = Some(new_path.join(relative_path));
            let source_name = document.name.clone();
            let source_path = document.path.clone();
            let language = document.language;
            let static_diagnostics = document
                .diagnostics
                .as_mut()
                .map(Arc::make_mut)
                .into_iter()
                .flatten();
            let runtime_diagnostics = Arc::make_mut(&mut document.runtime_diagnostics).iter_mut();
            for diagnostic in static_diagnostics.chain(runtime_diagnostics) {
                diagnostic.source_name.clone_from(&source_name);
                diagnostic.source_path.clone_from(&source_path);
                diagnostic.language = language;
            }
        }
        if clear_execution_diagnostics {
            self.clear_execution_diagnostics();
        }

        if let Some(root) = self.project_root.clone() {
            self.refresh_project_scan(root, sender);
        }
        self.output_status = self.text("Item renomeado.").to_string();
    }

    pub(super) fn delete_project_item(&mut self, path: PathBuf, sender: ComponentSender<Self>) {
        let is_directory = match self.validate_project_item(&path) {
            Ok(is_directory) => is_directory,
            Err(error) => {
                self.output_status = error;
                return;
            }
        };
        let result = if is_directory {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if let Err(error) = result {
            self.output_status =
                format!("{}: {error}", self.text("Não foi possível excluir o item"));
            return;
        }

        let removed_documents = self
            .documents
            .iter()
            .filter(|document| {
                document.path.as_deref().is_some_and(|document_path| {
                    document_path == path || (is_directory && document_path.starts_with(&path))
                })
            })
            .map(|document| document.id)
            .collect::<Vec<_>>();
        for id in removed_documents {
            self.close_document(id);
        }

        self.project_files = self
            .project_files
            .iter()
            .filter(|item| item.path != path && !item.path.starts_with(&path))
            .cloned()
            .collect::<Vec<_>>()
            .into();
        if let Some(root) = self.project_root.clone() {
            self.refresh_project_scan(root, sender);
        }
        self.output_status = self.text("Item excluído.").to_string();
    }

    pub(super) fn create_project(
        &mut self,
        parent: PathBuf,
        name: String,
        template: ProjectTemplate,
        sender: ComponentSender<Self>,
    ) {
        let name = name.trim();
        if !is_valid_directory_name(name) {
            self.output_status = self
                .text("Digite um nome válido para o projeto.")
                .to_string();
            return;
        }

        let root = parent.join(name);
        if let Err(error) = fs::create_dir(&root) {
            self.output_status = if error.kind() == std::io::ErrorKind::AlreadyExists {
                self.text("Já existe um projeto com esse nome.").to_string()
            } else {
                format!("{}: {error}", self.text("Não foi possível criar o projeto"))
            };
            return;
        }

        let source_path = root.join(template.file_name());
        let sample = crate::languages::integration::for_language(template.language())
            .contextual_sample
            .map(|render| render(template.sample(), self.robot_world))
            .unwrap_or_else(|| template.sample().to_owned());
        if let Err(error) = fs::write(&source_path, sample) {
            let _ = fs::remove_file(&source_path);
            let cleanup_error = fs::remove_dir(&root).err();
            self.output_status = match cleanup_error {
                Some(cleanup_error) => format!(
                    "{}: {error} ({}: {cleanup_error})",
                    self.text("Não foi possível criar o projeto"),
                    self.text("Não foi possível remover a pasta incompleta")
                ),
                None => format!("{}: {error}", self.text("Não foi possível criar o projeto")),
            };
            return;
        }

        self.output_status = self.text("Projeto criado").to_string();
        sender.input(MainWindowMsg::ProjectSelected(root));
    }
}
