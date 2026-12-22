use super::*;
use crate::languages::project_templates::{ProjectTemplateCategory, ProjectTemplateGroup};

pub(in crate::app::window) fn show_open_project_dialog(
    parent: &impl IsA<gtk::Window>,
    language: UiLanguage,
    sender: ComponentSender<MainWindow>,
    close_parent_on_success: Option<gtk::Window>,
) {
    let dialog = gtk::FileDialog::new();
    dialog.set_title(tr(language, "Abrir pasta de projeto"));
    dialog.set_modal(true);
    dialog.select_folder(
        Some(parent),
        None::<&gtk::gio::Cancellable>,
        move |result| match result {
            Ok(folder) => match folder.path() {
                Some(path) => {
                    if let Some(window) = close_parent_on_success {
                        window.close();
                    }
                    sender.input(MainWindowMsg::ProjectSelected(path));
                }
                None => sender.input(MainWindowMsg::FileOperationFailed(
                    tr(language, "Selecione uma pasta local para abrir.").to_string(),
                )),
            },
            Err(error) if error.matches(gtk::gio::IOErrorEnum::Cancelled) => {}
            Err(error) => sender.input(MainWindowMsg::FileOperationFailed(format!(
                "{}: {error}",
                tr(language, "Não foi possível abrir a pasta")
            ))),
        },
    );
}

struct ProjectTemplateLabels {
    name: &'static str,
    detail: &'static str,
    selector: &'static str,
}

fn project_template_labels(template: ProjectTemplate) -> ProjectTemplateLabels {
    match template {
        ProjectTemplate::GPortugol => ProjectTemplateLabels {
            name: "G-Portugol",
            detail: ".gpt",
            selector: "G-Portugol (.gpt)",
        },
        ProjectTemplate::Visualg => ProjectTemplateLabels {
            name: "VisuAlg",
            detail: ".alg",
            selector: "VisuAlg (.alg)",
        },
        ProjectTemplate::Portugol20 => ProjectTemplateLabels {
            name: "Portugol Studio 2.0",
            detail: ".por",
            selector: "Portugol Studio 2.0 (.por)",
        },
        ProjectTemplate::Mapler => ProjectTemplateLabels {
            name: "Mapler",
            detail: ".mapler",
            selector: "Mapler (.mapler)",
        },
        ProjectTemplate::PotigolClassic => ProjectTemplateLabels {
            name: "Potigol Clássico",
            detail: ".poti",
            selector: "Potigol Clássico",
        },
        ProjectTemplate::PotigolJerimum => ProjectTemplateLabels {
            name: "Potigol Jerimum (Jogo 2D)",
            detail: ".poti",
            selector: "Potigol Jerimum (Jogo 2D)",
        },
        ProjectTemplate::Calango => ProjectTemplateLabels {
            name: "Calango",
            detail: ".clg",
            selector: "Calango (.clg)",
        },
        ProjectTemplate::PseInt => ProjectTemplateLabels {
            name: "PSeInt",
            detail: ".psc",
            selector: "PSeInt (.psc)",
        },
        ProjectTemplate::Sl => ProjectTemplateLabels {
            name: "SL (SLE)",
            detail: ".sl",
            selector: "SL (SLE) (.sl)",
        },
        ProjectTemplate::Glossa => ProjectTemplateLabels {
            name: "Glossa",
            detail: ".glossa",
            selector: "Glossa (.glossa)",
        },
        ProjectTemplate::Cambridge => ProjectTemplateLabels {
            name: "Cambridge",
            detail: ".cpseudo",
            selector: "Cambridge (.cpseudo)",
        },
        ProjectTemplate::AlgoBox => ProjectTemplateLabels {
            name: "AlgoBox",
            detail: ".algobox",
            selector: "AlgoBox (.algobox)",
        },
        ProjectTemplate::Lse => ProjectTemplateLabels {
            name: "LSE",
            detail: ".lse",
            selector: "LSE (.lse)",
        },
        ProjectTemplate::ApCsp => ProjectTemplateLabels {
            name: "Pseudocódigo AP CSP",
            detail: ".apcsp",
            selector: "Pseudocódigo AP CSP (.apcsp)",
        },
    }
}

#[cfg(test)]
pub(in crate::app::window) fn project_template_variant_labels(
    group: ProjectTemplateGroup,
) -> Vec<&'static str> {
    ProjectTemplate::in_group(group)
        .into_iter()
        .map(|template| project_template_labels(template).selector)
        .collect()
}

fn project_template_group_name(group: ProjectTemplateGroup) -> &'static str {
    group.display_name()
}

fn update_project_language_choices(
    choices: &[(ProjectTemplateGroup, String, gtk::Button)],
    query: &str,
    filter: u32,
    empty_state: &gtk::Label,
) {
    let query = query.trim().to_lowercase();
    let mut visible_count = 0;
    for (group, searchable_text, button) in choices {
        let matches_filter = match filter {
            1 => group.category() == ProjectTemplateCategory::Pseudolanguage,
            2 => group.category() == ProjectTemplateCategory::EducationalLanguage,
            _ => true,
        };
        let visible = matches_filter && (query.is_empty() || searchable_text.contains(&query));
        button.set_visible(visible);
        if visible {
            visible_count += 1;
        }
    }
    empty_state.set_visible(visible_count == 0);
}

fn update_project_template_details(
    template: ProjectTemplate,
    ui_language: UiLanguage,
    summary_title: &gtk::Label,
    summary_detail: &gtk::Label,
    variant_field: &gtk::Box,
    variant_label: &gtk::Label,
    variant_rows: &[(ProjectTemplateGroup, gtk::Box)],
    variant_choices: &[(ProjectTemplateGroup, ProjectTemplate, gtk::Button)],
) {
    let group = template.group();
    summary_title.set_text(project_template_group_name(group));
    summary_detail.set_text(&format!(
        "{}  ·  .{}",
        tr(ui_language, project_template_labels(template).name),
        template.language().extension()
    ));
    let has_variants = variant_rows
        .iter()
        .any(|(row_group, _)| *row_group == group);
    variant_field.set_visible(has_variants);
    if has_variants {
        variant_label.set_text(&format!(
            "{} {}",
            tr(ui_language, "Variante do"),
            project_template_group_name(group)
        ));
    }
    for (row_group, row) in variant_rows {
        row.set_visible(*row_group == group);
    }
    for (choice_group, choice_template, button) in variant_choices {
        if *choice_group == group && *choice_template == template {
            button.add_css_class("selected");
        } else {
            button.remove_css_class("selected");
        }
    }
}

fn update_project_destination_preview(
    preview: &gtk::Label,
    parent_folder: &Path,
    project_name: &str,
    ui_language: UiLanguage,
) {
    let destination = if project_name.trim().is_empty() {
        parent_folder.to_path_buf()
    } else {
        parent_folder.join(project_name.trim())
    };
    let text = format!(
        "{} {}",
        tr(ui_language, "A pasta do projeto será criada em"),
        destination.display()
    );
    preview.set_text(&text);
    preview.set_tooltip_text(Some(&text));
}

fn update_project_wizard_step(
    step: u8,
    language_indicator: &gtk::Label,
    details_indicator: &gtk::Label,
    progress: &gtk::Box,
    language_label: &gtk::Label,
    details_label: &gtk::Label,
) {
    let language_complete = step > 1;
    if language_complete {
        language_indicator.remove_css_class("selected");
        language_indicator.add_css_class("completed");
        language_label.remove_css_class("selected");
        language_label.add_css_class("completed");
    } else {
        language_indicator.remove_css_class("completed");
        language_indicator.add_css_class("selected");
        language_label.remove_css_class("completed");
        language_label.add_css_class("selected");
    }

    if step > 1 {
        details_indicator.add_css_class("selected");
        details_label.add_css_class("selected");
    } else {
        details_indicator.remove_css_class("selected");
        details_label.remove_css_class("selected");
    }

    progress.set_size_request(if step > 1 { 292 } else { 146 }, 2);
}

pub(in crate::app::window) fn show_new_project_dialog(
    parent: &gtk::ApplicationWindow,
    ui_language: UiLanguage,
    default_template: ProjectTemplate,
    initial_dark: bool,
    sender: ComponentSender<MainWindow>,
) {
    let dialog = gtk::Window::new();
    dialog.set_title(Some(tr(ui_language, "Criar projeto")));
    dialog.set_default_size(940, 650);
    dialog.set_resizable(true);
    dialog.set_transient_for(Some(parent));
    dialog.set_modal(true);
    dialog.add_css_class("potoo-window");
    dialog.add_css_class("potoo-dialog-window");
    if initial_dark {
        dialog.add_css_class("potoo-dark");
    }
    set_dialog_titlebar(&dialog, ui_language, "Criar projeto");

    let dialog_for_cancel = dialog.clone();
    let dialog_for_create = dialog.clone();
    let parent = dialog.clone().upcast::<gtk::Window>();
    let wizard = build_new_project_wizard(
        parent,
        ui_language,
        default_template,
        sender,
        move || dialog_for_cancel.close(),
        move || dialog_for_create.close(),
    );
    dialog.set_child(Some(&wizard));
    dialog.present();
}

pub(in crate::app::window) fn build_new_project_wizard(
    parent: gtk::Window,
    ui_language: UiLanguage,
    default_template: ProjectTemplate,
    sender: ComponentSender<MainWindow>,
    on_cancel: impl Fn() + 'static,
    on_create: impl Fn() + 'static,
) -> gtk::Widget {
    let dialog_content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    dialog_content.add_css_class("potoo-dialog-surface");
    dialog_content.add_css_class("potoo-project-wizard-surface");
    dialog_content.set_vexpand(true);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
    content.add_css_class("potoo-dialog-body");
    content.set_vexpand(true);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.set_margin_top(20);
    content.set_margin_bottom(20);

    let step_row = gtk::Box::new(gtk::Orientation::Vertical, 3);
    step_row.add_css_class("potoo-project-wizard-steps");
    step_row.set_width_request(584);
    step_row.set_halign(gtk::Align::Center);

    let step_track = gtk::Overlay::new();
    step_track.set_size_request(584, 26);
    let step_track_line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    step_track_line.add_css_class("potoo-project-stepper-track");
    step_track_line.set_size_request(292, 2);
    step_track_line.set_halign(gtk::Align::Center);
    step_track_line.set_valign(gtk::Align::Center);
    step_track.set_child(Some(&step_track_line));

    let step_progress = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    step_progress.add_css_class("potoo-project-stepper-progress");
    step_progress.set_size_request(146, 2);
    step_progress.set_margin_start(146);
    step_progress.set_halign(gtk::Align::Start);
    step_progress.set_valign(gtk::Align::Center);
    step_track.add_overlay(&step_progress);

    let indicator_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    indicator_row.set_hexpand(true);
    indicator_row.set_vexpand(true);
    let language_indicator = gtk::Label::new(Some("1"));
    language_indicator.add_css_class("potoo-project-step-indicator");
    language_indicator.set_size_request(24, 24);
    language_indicator.set_hexpand(true);
    language_indicator.set_halign(gtk::Align::Center);
    language_indicator.set_valign(gtk::Align::Center);
    let details_indicator = gtk::Label::new(Some("2"));
    details_indicator.add_css_class("potoo-project-step-indicator");
    details_indicator.set_size_request(24, 24);
    details_indicator.set_hexpand(true);
    details_indicator.set_halign(gtk::Align::Center);
    details_indicator.set_valign(gtk::Align::Center);
    indicator_row.append(&language_indicator);
    indicator_row.append(&details_indicator);
    step_track.add_overlay(&indicator_row);
    step_row.append(&step_track);

    let step_labels = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    step_labels.set_size_request(584, -1);
    let language_step = gtk::Label::new(Some(tr(ui_language, "Linguagem")));
    language_step.add_css_class("potoo-project-step-label");
    language_step.set_hexpand(true);
    let details_step = gtk::Label::new(Some(tr(ui_language, "Detalhes do projeto")));
    details_step.add_css_class("potoo-project-step-label");
    details_step.set_hexpand(true);
    step_labels.append(&language_step);
    step_labels.append(&details_step);
    step_row.append(&step_labels);
    update_project_wizard_step(
        1,
        &language_indicator,
        &details_indicator,
        &step_progress,
        &language_step,
        &details_step,
    );
    content.append(&step_row);

    let pages = gtk::Stack::new();
    pages.set_hexpand(true);
    pages.set_vexpand(true);
    pages.set_transition_type(gtk::StackTransitionType::SlideLeftRight);

    let language_page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let language_intro = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let language_heading =
        gtk::Label::new(Some(tr(ui_language, "Escolha uma linguagem para começar")));
    language_heading.set_xalign(0.0);
    language_heading.set_wrap(true);
    language_heading.add_css_class("potoo-project-language-heading");
    let language_description = gtk::Label::new(Some(tr(
        ui_language,
        "Filtre por grupo e selecione a linguagem do projeto.",
    )));
    language_description.set_xalign(0.0);
    language_description.set_wrap(true);
    language_description.add_css_class("potoo-dialog-intro");
    language_intro.append(&language_heading);
    language_intro.append(&language_description);
    language_page.append(&language_intro);

    let search = gtk::Entry::new();
    search.set_placeholder_text(Some(tr(ui_language, "Buscar linguagem")));
    search.set_icon_from_icon_name(
        gtk::EntryIconPosition::Primary,
        Some("system-search-symbolic"),
    );
    search.set_icon_activatable(gtk::EntryIconPosition::Primary, false);
    search.add_css_class("potoo-project-search");
    language_page.append(&search);

    let filter_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    filter_row.add_css_class("potoo-project-filter-row");
    let filter_labels = ["Todas", "Pseudolinguagens", "Linguagens educacionais"];
    let filter_buttons = filter_labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let button = gtk::Button::with_label(tr(ui_language, label));
            button.add_css_class("potoo-project-filter-chip");
            if index == 0 {
                button.add_css_class("selected");
            }
            filter_row.append(&button);
            button
        })
        .collect::<Vec<_>>();
    language_page.append(&filter_row);

    let language_scroll = gtk::ScrolledWindow::builder()
        .max_content_height(275)
        .propagate_natural_height(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .build();
    language_scroll.add_css_class("potoo-project-language-scroll");
    let language_list = gtk::Box::new(gtk::Orientation::Vertical, 8);
    language_list.add_css_class("potoo-project-language-list");
    language_scroll.set_child(Some(&language_list));
    language_page.append(&language_scroll);

    let empty_language_state =
        gtk::Label::new(Some(tr(ui_language, "Nenhuma linguagem encontrada.")));
    empty_language_state.add_css_class("potoo-project-empty-filter");
    empty_language_state.set_visible(false);
    language_page.append(&empty_language_state);

    let language_groups = ProjectTemplateGroup::ALL
        .into_iter()
        .filter_map(|group| {
            let templates = ProjectTemplate::in_group(group);
            let template = templates.first()?;
            let detail = if templates.len() == 1 {
                format!(".{}", template.language().extension())
            } else {
                format!("{} {}", templates.len(), tr(ui_language, "variantes"))
            };
            Some((group, detail))
        })
        .collect::<Vec<_>>();
    let selected_template = Rc::new(Cell::new(default_template));
    let selected_group = default_template.group();
    let mut language_choices = Vec::new();
    for (group, detail) in language_groups {
        let group_name = project_template_group_name(group);
        let button = language_option_button(group_name, &detail);
        button.add_css_class("potoo-project-language-choice");
        button.add_css_class("potoo-project-language-result");
        button.set_halign(gtk::Align::Fill);
        button.set_hexpand(true);
        if group == selected_group {
            button.add_css_class("selected");
        }
        language_list.append(&button);

        let variants = ProjectTemplate::in_group(group)
            .into_iter()
            .flat_map(|template| {
                let labels = project_template_labels(template);
                [
                    labels.name.to_string(),
                    tr(ui_language, labels.name).to_string(),
                    labels.detail.to_string(),
                    labels.selector.to_string(),
                ]
            })
            .collect::<Vec<_>>()
            .join(" ");
        let searchable_text = format!("{group_name} {detail} {variants}").to_lowercase();
        language_choices.push((group, searchable_text, button));
    }

    let selected_filter = Rc::new(Cell::new(0_u32));
    search.connect_changed({
        let choices = language_choices.clone();
        let empty_state = empty_language_state.clone();
        let selected_filter = selected_filter.clone();
        move |entry| {
            update_project_language_choices(
                &choices,
                entry.text().as_str(),
                selected_filter.get(),
                &empty_state,
            );
        }
    });
    for (index, button) in filter_buttons.iter().enumerate() {
        let choices = language_choices.clone();
        let search = search.clone();
        let empty_state = empty_language_state.clone();
        let selected_filter = selected_filter.clone();
        let buttons = filter_buttons.clone();
        let index = index as u32;
        button.connect_clicked(move |selected_button| {
            selected_filter.set(index);
            for filter_button in &buttons {
                filter_button.remove_css_class("selected");
            }
            selected_button.add_css_class("selected");
            update_project_language_choices(
                &choices,
                search.text().as_str(),
                selected_filter.get(),
                &empty_state,
            );
        });
    }
    update_project_language_choices(
        &language_choices,
        "",
        selected_filter.get(),
        &empty_language_state,
    );

    let details_page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let details_description = gtk::Label::new(Some(tr(
        ui_language,
        "Defina o nome e a pasta onde o projeto será criado.",
    )));
    details_description.set_xalign(0.0);
    details_description.set_wrap(true);
    details_description.add_css_class("potoo-dialog-intro");
    details_page.append(&details_description);

    let summary = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    summary.add_css_class("potoo-project-selection-summary");
    let summary_title = gtk::Label::new(None);
    summary_title.set_xalign(0.0);
    summary_title.add_css_class("potoo-project-selection-title");
    let summary_detail = gtk::Label::new(None);
    summary_detail.set_xalign(0.0);
    summary_detail.set_hexpand(true);
    summary_detail.set_halign(gtk::Align::End);
    summary_detail.add_css_class("potoo-project-selection-detail");
    summary.append(&summary_title);
    summary.append(&summary_detail);
    details_page.append(&summary);

    let variant_field = gtk::Box::new(gtk::Orientation::Vertical, 6);
    variant_field.add_css_class("potoo-dialog-field");
    let variant_label = gtk::Label::new(None);
    variant_label.set_xalign(0.0);
    variant_label.add_css_class("potoo-project-field-label");
    variant_field.append(&variant_label);
    let mut variant_rows = Vec::new();
    let mut variant_choices = Vec::new();
    for group in ProjectTemplateGroup::ALL {
        let templates = ProjectTemplate::in_group(group);
        if templates.len() > 1 {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.set_homogeneous(true);
            row.set_hexpand(true);
            for template in templates {
                let labels = project_template_labels(template);
                let detail = format!(".{}", template.language().extension());
                let button = language_option_button(tr(ui_language, labels.name), &detail);
                button.add_css_class("potoo-project-variant-choice");
                button.set_hexpand(true);
                button.set_halign(gtk::Align::Fill);
                row.append(&button);
                variant_choices.push((group, template, button));
            }
            variant_field.append(&row);
            variant_rows.push((group, row));
        }
    }
    let name_field = gtk::Box::new(gtk::Orientation::Vertical, 6);
    name_field.add_css_class("potoo-dialog-field");
    name_field.set_hexpand(true);
    let name_label = gtk::Label::new(Some(tr(ui_language, "Nome do projeto")));
    name_label.set_xalign(0.0);
    name_label.add_css_class("potoo-project-field-label");
    let name = gtk::Entry::new();
    name.set_placeholder_text(Some(tr(ui_language, "Por exemplo: Meu primeiro projeto")));
    name.set_text(&format!(
        "{} {}",
        tr(ui_language, "Meu Projeto"),
        tr(ui_language, project_template_labels(default_template).name)
    ));
    name.add_css_class("potoo-project-name-entry");
    name_field.append(&name_label);
    name_field.append(&name);

    details_page.append(&name_field);
    details_page.append(&variant_field);

    let initial_folder = project_default_directory();
    let selected_folder = Rc::new(RefCell::new(initial_folder.clone()));
    let location_field = gtk::Box::new(gtk::Orientation::Vertical, 6);
    location_field.add_css_class("potoo-dialog-field");
    let location_label = gtk::Label::new(Some(tr(ui_language, "Local do projeto")));
    location_label.set_xalign(0.0);
    location_label.add_css_class("potoo-project-field-label");
    let location_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let location = gtk::Label::new(Some(&initial_folder.display().to_string()));
    location.set_xalign(0.0);
    location.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    location.set_hexpand(true);
    location.add_css_class("potoo-project-location");
    location.set_tooltip_text(Some(&initial_folder.display().to_string()));
    let choose_folder = gtk::Button::with_label(tr(ui_language, "Escolher pasta"));
    choose_folder.add_css_class("potoo-project-location-button");
    location_row.append(&location);
    location_row.append(&choose_folder);
    location_field.append(&location_label);
    location_field.append(&location_row);
    details_page.append(&location_field);

    let destination_preview = gtk::Label::new(None);
    destination_preview.set_xalign(0.0);
    destination_preview.set_wrap(true);
    destination_preview.add_css_class("potoo-project-destination-preview");
    details_page.append(&destination_preview);

    let error_label = gtk::Label::new(Some(tr(
        ui_language,
        "Digite um nome válido para o projeto.",
    )));
    error_label.set_xalign(0.0);
    error_label.add_css_class("potoo-project-error");
    error_label.set_visible(false);
    details_page.append(&error_label);

    update_project_template_details(
        default_template,
        ui_language,
        &summary_title,
        &summary_detail,
        &variant_field,
        &variant_label,
        &variant_rows,
        &variant_choices,
    );
    update_project_destination_preview(
        &destination_preview,
        &initial_folder,
        &name.text(),
        ui_language,
    );

    pages.add_named(&language_page, Some("language"));
    pages.add_named(&details_page, Some("details"));
    pages.set_visible_child_name("language");
    content.append(&pages);

    let custom_project_name = Rc::new(Cell::new(false));
    let applying_default_name = Rc::new(Cell::new(false));
    let apply_template_selection: Rc<dyn Fn(ProjectTemplate)> = {
        let selected_template = selected_template.clone();
        let summary_title = summary_title.clone();
        let summary_detail = summary_detail.clone();
        let variant_field = variant_field.clone();
        let variant_label = variant_label.clone();
        let variant_rows = variant_rows.clone();
        let variant_choices = variant_choices.clone();
        let name = name.clone();
        let custom_project_name = custom_project_name.clone();
        let applying_default_name = applying_default_name.clone();
        let destination_preview = destination_preview.clone();
        let selected_folder = selected_folder.clone();
        Rc::new(move |template| {
            selected_template.set(template);
            update_project_template_details(
                template,
                ui_language,
                &summary_title,
                &summary_detail,
                &variant_field,
                &variant_label,
                &variant_rows,
                &variant_choices,
            );
            if !custom_project_name.get() {
                applying_default_name.set(true);
                name.set_text(&format!(
                    "{} {}",
                    tr(ui_language, "Meu Projeto"),
                    tr(ui_language, project_template_labels(template).name)
                ));
                applying_default_name.set(false);
            }
            update_project_destination_preview(
                &destination_preview,
                &selected_folder.borrow(),
                &name.text(),
                ui_language,
            );
        })
    };

    for (group, _, button) in &language_choices {
        let group = *group;
        let button = button.clone();
        let choices = language_choices.clone();
        let current_template = selected_template.clone();
        let apply_template_selection = apply_template_selection.clone();
        button.connect_clicked(move |_| {
            for (choice_group, _, choice_button) in &choices {
                if *choice_group == group {
                    choice_button.add_css_class("selected");
                } else {
                    choice_button.remove_css_class("selected");
                }
            }
            let template = if current_template.get().group() == group {
                current_template.get()
            } else {
                ProjectTemplate::in_group(group)
                    .first()
                    .copied()
                    .unwrap_or(ProjectTemplate::Calango)
            };
            apply_template_selection(template);
        });
    }
    for (group, template, button) in &variant_choices {
        let group = *group;
        let template = *template;
        let button = button.clone();
        let apply_template_selection = apply_template_selection.clone();
        button.connect_clicked(move |_| {
            if template.group() == group {
                apply_template_selection(template);
            }
        });
    }

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.add_css_class("potoo-dialog-actions");
    actions.set_hexpand(true);
    let cancel_button = gtk::Button::with_label(tr(ui_language, "Cancelar"));
    cancel_button.add_css_class("potoo-destructive-button");
    let actions_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    actions_spacer.set_hexpand(true);
    let back_button = gtk::Button::with_label(tr(ui_language, "Voltar"));
    back_button.add_css_class("potoo-project-cancel-button");
    back_button.set_visible(false);
    let continue_button = gtk::Button::with_label(tr(ui_language, "Continuar"));
    continue_button.add_css_class("potoo-run-button");
    let create_button = gtk::Button::with_label(tr(ui_language, "Criar projeto"));
    create_button.add_css_class("potoo-run-button");
    create_button.set_visible(false);
    actions.append(&cancel_button);
    actions.append(&actions_spacer);
    actions.append(&back_button);
    actions.append(&continue_button);
    actions.append(&create_button);
    dialog_content.append(&content);
    dialog_content.append(&actions);

    cancel_button.connect_clicked(move |_| on_cancel());

    let pages_for_continue = pages.clone();
    let language_indicator_for_continue = language_indicator.clone();
    let details_indicator_for_continue = details_indicator.clone();
    let progress_for_continue = step_progress.clone();
    let language_step_for_continue = language_step.clone();
    let details_step_for_continue = details_step.clone();
    let back_for_continue = back_button.clone();
    let continue_for_continue = continue_button.clone();
    let create_for_continue = create_button.clone();
    continue_button.connect_clicked(move |_| {
        pages_for_continue.set_visible_child_name("details");
        update_project_wizard_step(
            2,
            &language_indicator_for_continue,
            &details_indicator_for_continue,
            &progress_for_continue,
            &language_step_for_continue,
            &details_step_for_continue,
        );
        back_for_continue.set_visible(true);
        continue_for_continue.set_visible(false);
        create_for_continue.set_visible(true);
    });

    let pages_for_back = pages.clone();
    let language_indicator_for_back = language_indicator.clone();
    let details_indicator_for_back = details_indicator.clone();
    let progress_for_back = step_progress.clone();
    let language_step_for_back = language_step.clone();
    let details_step_for_back = details_step.clone();
    let back_for_back = back_button.clone();
    let continue_for_back = continue_button.clone();
    let create_for_back = create_button.clone();
    back_button.connect_clicked(move |_| {
        pages_for_back.set_visible_child_name("language");
        update_project_wizard_step(
            1,
            &language_indicator_for_back,
            &details_indicator_for_back,
            &progress_for_back,
            &language_step_for_back,
            &details_step_for_back,
        );
        back_for_back.set_visible(false);
        continue_for_back.set_visible(true);
        create_for_back.set_visible(false);
    });

    let parent_for_picker = parent.clone();
    let selected_folder_for_picker = selected_folder.clone();
    let location_for_picker = location.clone();
    let destination_preview_for_picker = destination_preview.clone();
    let name_for_picker = name.clone();
    let sender_for_picker = sender.clone();
    choose_folder.connect_clicked(move |_| {
        let picker = gtk::FileDialog::new();
        picker.set_title(tr(ui_language, "Escolha a pasta de destino"));
        picker.set_modal(true);
        let current_folder = selected_folder_for_picker.borrow().clone();
        picker.set_initial_folder(Some(&gtk::gio::File::for_path(current_folder)));
        let selected_folder_for_result = selected_folder_for_picker.clone();
        let location_for_result = location_for_picker.clone();
        let destination_preview_for_result = destination_preview_for_picker.clone();
        let name_for_result = name_for_picker.clone();
        let sender_for_result = sender_for_picker.clone();
        picker.select_folder(
            Some(&parent_for_picker),
            None::<&gtk::gio::Cancellable>,
            move |result| match result {
                Ok(folder) => match folder.path() {
                    Some(path) => {
                        selected_folder_for_result.replace(path.clone());
                        let path_text = path.display().to_string();
                        location_for_result.set_text(&path_text);
                        location_for_result.set_tooltip_text(Some(&path_text));
                        update_project_destination_preview(
                            &destination_preview_for_result,
                            &path,
                            &name_for_result.text(),
                            ui_language,
                        );
                    }
                    None => sender_for_result.input(MainWindowMsg::FileOperationFailed(
                        tr(
                            ui_language,
                            "Selecione uma pasta local para criar o projeto.",
                        )
                        .to_string(),
                    )),
                },
                Err(error) if error.matches(gtk::gio::IOErrorEnum::Cancelled) => {}
                Err(error) => sender_for_result.input(MainWindowMsg::FileOperationFailed(format!(
                    "{}: {error}",
                    tr(ui_language, "Não foi possível escolher a pasta do projeto")
                ))),
            },
        );
    });

    let name_for_create = name.clone();
    let error_for_create = error_label.clone();
    let selected_template_for_create = selected_template.clone();
    let selected_folder_for_create = selected_folder.clone();
    create_button.connect_clicked(move |_| {
        let project_name = name_for_create.text().to_string();
        if !is_valid_directory_name(project_name.trim()) {
            error_for_create.set_visible(true);
            return;
        }
        sender.input(MainWindowMsg::CreateProject(
            selected_folder_for_create.borrow().clone(),
            project_name,
            selected_template_for_create.get(),
        ));
        on_create();
    });

    name.connect_changed({
        let custom_project_name = custom_project_name.clone();
        let applying_default_name = applying_default_name.clone();
        let destination_preview = destination_preview.clone();
        let selected_folder = selected_folder.clone();
        let create_button = create_button.clone();
        let error_label = error_label.clone();
        move |entry| {
            if !applying_default_name.get() {
                custom_project_name.set(true);
            }
            let project_name = entry.text();
            create_button.set_sensitive(!project_name.trim().is_empty());
            if !project_name.trim().is_empty() {
                error_label.set_visible(false);
            }
            update_project_destination_preview(
                &destination_preview,
                &selected_folder.borrow(),
                project_name.as_str(),
                ui_language,
            );
        }
    });
    let create_button_for_entry = create_button.clone();
    name.connect_activate(move |_| create_button_for_entry.emit_clicked());

    dialog_content.upcast()
}

pub(in crate::app::window) fn project_default_directory() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub(in crate::app::window) fn project_directory_options(
    root: &Path,
    language: UiLanguage,
    files: &[ProjectFile],
) -> Vec<(String, PathBuf)> {
    let root_label = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| tr(language, "Pasta do projeto").to_string());
    let mut folders = vec![(root_label, PathBuf::new())];
    folders.extend(files.iter().filter(|file| file.is_directory).map(|file| {
        (
            file.relative_path.clone(),
            PathBuf::from(&file.relative_path),
        )
    }));
    folders
}

#[cfg(test)]
mod template_selector_tests {
    use super::project_template_variant_labels;
    use crate::languages::project_templates::ProjectTemplateGroup;

    #[test]
    fn variant_labels_follow_the_catalog_order() {
        assert_eq!(
            project_template_variant_labels(ProjectTemplateGroup::Portugol),
            [
                "G-Portugol (.gpt)",
                "VisuAlg (.alg)",
                "Portugol Studio 2.0 (.por)",
                "Mapler (.mapler)",
            ]
        );
        assert_eq!(
            project_template_variant_labels(ProjectTemplateGroup::Potigol),
            ["Potigol Clássico", "Potigol Jerimum (Jogo 2D)"]
        );
    }
}
