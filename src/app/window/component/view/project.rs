use super::*;

fn project_file_context_matches(
    current: &Arc<[sidebar::ProjectFile]>,
    next: &Arc<[sidebar::ProjectFile]>,
) -> bool {
    Arc::ptr_eq(current, next)
}

fn project_file_tree_matches(
    files: &Arc<[sidebar::ProjectFile]>,
    active_path: Option<&PathBuf>,
    displayed_files: &Arc<[sidebar::ProjectFile]>,
    displayed_active_path: Option<&PathBuf>,
) -> bool {
    project_file_context_matches(files, displayed_files) && active_path == displayed_active_path
}

impl MainWindow {
    pub(super) fn sync_new_item_context_view(&self, widgets: &mut MainUi) {
        let ui = widgets;
        let project_root_matches =
            { ui.project_root_for_new_items.borrow().as_deref() == self.project_root.as_deref() };
        if !project_root_matches {
            ui.project_root_for_new_items
                .replace(self.project_root.clone());
        }
        let project_files_match = {
            let current = ui.project_files_for_new_items.borrow();
            project_file_context_matches(&current, &self.project_files)
        };
        if !project_files_match {
            ui.project_files_for_new_items
                .replace(Arc::clone(&self.project_files));
        }
        let active_project_language = self
            .active_document_id
            .and_then(|active_id| {
                self.documents
                    .iter()
                    .find(|document| document.id == active_id)
            })
            .filter(|document| {
                document.path.as_deref().is_some_and(|path| {
                    self.project_root
                        .as_deref()
                        .is_some_and(|root| path.starts_with(root))
                })
            })
            .map(|document| document.language)
            .or_else(|| {
                self.project_files
                    .iter()
                    .filter(|file| !file.is_directory)
                    .find_map(|file| Language::from_path(&file.path))
            })
            .unwrap_or(self.new_file_language);
        ui.default_new_language.set(active_project_language);
    }
    pub(super) fn sync_workspace_view(
        &self,
        widgets: &mut MainUi,
        view: &ViewContext<'_>,
        sender: ComponentSender<MainWindow>,
    ) {
        let ui = widgets;
        let active_document = view.active_document;
        let workspace_can_be_shown = self.start_page_visible || ui.workspace.is_some();
        if ui.displayed_start_page != self.start_page_visible && workspace_can_be_shown {
            if ui.displayed_start_page && !self.start_page_visible {
                ui.window.maximize();
            }
            ui.main_stack
                .set_visible_child_name(if self.start_page_visible {
                    "start"
                } else {
                    "workspace"
                });
            ui.run_button.set_visible(!self.start_page_visible);
            ui.project_title.set_text(if self.start_page_visible {
                tr(self.ui_language, "Início")
            } else {
                &self.project_name
            });
            ui.displayed_start_page = self.start_page_visible;
        }

        if ui.displayed_project_name != self.project_name {
            if !self.start_page_visible {
                ui.project_title.set_text(&self.project_name);
            }
            ui.project_label.set_text(&self.project_name);
            ui.displayed_project_name.clone_from(&self.project_name);
        }

        if ui.displayed_recent_paths != self.recent_paths {
            let recent_preview = &self.recent_paths[..self.recent_paths.len().min(2)];
            start_page::rebuild_recent_items(
                &ui.start_page.recent_list,
                recent_preview,
                self.ui_language,
                sender.clone(),
            );
            start_page::rebuild_recent_items(
                &ui.start_page.all_recent_list,
                &self.recent_paths,
                self.ui_language,
                sender.clone(),
            );
            ui.start_page
                .recent_more_button
                .set_visible(self.recent_paths.len() > 2);
            ui.displayed_recent_paths.clone_from(&self.recent_paths);
        }

        let active_path = active_document.and_then(|document| document.path.as_ref());
        let displayed_project_files_match = project_file_tree_matches(
            &self.project_files,
            active_path,
            &ui.displayed_project_files,
            ui.displayed_active_project_file.as_ref(),
        );
        let project_open = self.project_root.is_some();
        if !displayed_project_files_match || ui.displayed_project_open != project_open {
            ui.expanded_folders.borrow_mut().retain(|expanded| {
                self.project_files
                    .iter()
                    .any(|item| item.is_directory && item.path == *expanded)
            });
            sidebar::rebuild_file_list(
                &ui.file_list,
                Arc::clone(&self.project_files),
                active_path,
                project_open,
                self.project_root.as_deref(),
                &ui.empty_state,
                self.ui_language,
                &ui.expanded_folders,
                sender.clone(),
            );
            ui.displayed_project_files = Arc::clone(&self.project_files);
            ui.displayed_active_project_file = active_path.cloned();
            ui.displayed_project_open = project_open;
            ui.project_row.set_visible(project_open);
            ui.new_file_button.set_sensitive(project_open);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{project_file_context_matches, project_file_tree_matches};
    use crate::ui::components::sidebar::ProjectFile;
    use std::path::PathBuf;
    use std::sync::Arc;

    #[test]
    fn project_file_tree_match_tracks_shared_snapshot_and_selection() {
        let first = PathBuf::from("/workspace/primeiro.por");
        let second = PathBuf::from("/workspace/segundo.por");
        let files: Arc<[ProjectFile]> = vec![
            ProjectFile {
                path: first.clone(),
                relative_path: "primeiro.por".to_owned(),
                is_directory: false,
            },
            ProjectFile {
                path: second.clone(),
                relative_path: "segundo.por".to_owned(),
                is_directory: false,
            },
        ]
        .into();
        let displayed = Arc::clone(&files);

        assert!(project_file_tree_matches(
            &files,
            Some(&first),
            &displayed,
            Some(&first)
        ));
        assert!(!project_file_tree_matches(
            &files,
            Some(&second),
            &displayed,
            Some(&first)
        ));
        let same_contents: Arc<[ProjectFile]> = files.iter().cloned().collect::<Vec<_>>().into();
        assert!(!project_file_tree_matches(
            &same_contents,
            Some(&first),
            &displayed,
            Some(&first)
        ));
    }

    #[test]
    fn project_file_context_match_requires_the_same_shared_snapshot() {
        let file = ProjectFile {
            path: PathBuf::from("/workspace/src/principal.por"),
            relative_path: "src/principal.por".to_owned(),
            is_directory: false,
        };
        let current: Arc<[ProjectFile]> = vec![file.clone()].into();
        let same_snapshot = Arc::clone(&current);
        let equivalent_contents: Arc<[ProjectFile]> = vec![file].into();

        assert!(project_file_context_matches(&current, &same_snapshot));
        assert!(!project_file_context_matches(
            &current,
            &equivalent_contents
        ));
    }
}
