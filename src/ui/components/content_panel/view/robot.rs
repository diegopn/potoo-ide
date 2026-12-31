use super::*;
use crate::features::robot::{RobotFacing, RobotWorld};
use std::{cell::Cell, rc::Rc};

pub(super) struct RobotSimulatorUi {
    pub(super) panel: gtk::Box,
    pub(super) drawing_area: gtk::DrawingArea,
    pub(super) world: Rc<Cell<RobotWorld>>,
    pub(super) position_label: gtk::Label,
    pub(super) reset_button: gtk::Button,
    pub(super) configure_button: gtk::Button,
}

pub(super) fn build_robot_simulator(
    language: UiLanguage,
    sender: ComponentSender<MainWindow>,
) -> RobotSimulatorUi {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 10);
    panel.add_css_class("potoo-robot-simulator-panel");
    panel.set_size_request(306, -1);

    let title = gtk::Label::new(Some(tr(language, "Simulador")));
    title.set_xalign(0.0);
    title.add_css_class("potoo-learning-title");
    title.set_margin_start(18);
    title.set_margin_end(18);
    title.set_margin_top(18);
    panel.append(&title);

    let subtitle = gtk::Label::new(Some(tr(language, "Mundo do robô · AP CSP")));
    subtitle.set_xalign(0.0);
    subtitle.add_css_class("potoo-muted");
    subtitle.set_margin_start(18);
    subtitle.set_margin_end(18);
    panel.append(&subtitle);

    let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    separator.set_margin_start(18);
    separator.set_margin_end(18);
    panel.append(&separator);

    let grid_title = gtk::Label::new(Some(tr(language, "dimensões")));
    grid_title.set_xalign(0.0);
    grid_title.add_css_class("potoo-robot-simulator-section-title");
    grid_title.set_margin_start(18);
    grid_title.set_margin_end(18);
    panel.append(&grid_title);

    let world = Rc::new(Cell::new(RobotWorld::default()));
    let drawing_area = gtk::DrawingArea::new();
    drawing_area.set_content_width(190);
    drawing_area.set_content_height(190);
    drawing_area.set_halign(gtk::Align::Center);
    drawing_area.set_hexpand(true);
    drawing_area.add_css_class("potoo-robot-simulator-grid");
    let world_for_draw = world.clone();
    drawing_area.set_draw_func(move |area, context, width, height| {
        draw_robot_world(area, context, width, height, world_for_draw.get());
    });
    panel.append(&drawing_area);

    let legend = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    legend.set_halign(gtk::Align::Center);
    let robot_legend = gtk::Label::new(Some(tr(language, "▲ Robô")));
    robot_legend.add_css_class("potoo-robot-simulator-legend-robot");
    let obstacle_legend = gtk::Label::new(Some(tr(language, "■ Obstáculo")));
    obstacle_legend.add_css_class("potoo-robot-simulator-legend-obstacle");
    legend.append(&robot_legend);
    legend.append(&obstacle_legend);
    panel.append(&legend);

    let reset_button = gtk::Button::with_label(tr(language, "Reiniciar mundo"));
    reset_button.add_css_class("potoo-debugger-start");
    reset_button.set_margin_start(18);
    reset_button.set_margin_end(18);
    let sender_for_reset = sender.clone();
    reset_button.connect_clicked(move |_| {
        sender_for_reset.input(MainWindowMsg::ResetRobotWorld);
    });
    panel.append(&reset_button);

    let configure_button = gtk::Button::with_label(tr(language, "Configurações"));
    configure_button.set_margin_start(18);
    configure_button.set_margin_end(18);
    let world_for_configure = world.clone();
    configure_button.connect_clicked(move |button| {
        show_robot_configuration(button, language, world_for_configure.get(), sender.clone());
    });
    panel.append(&configure_button);

    let position_label =
        gtk::Label::new(Some(&robot_position_text(language, RobotWorld::default())));
    position_label.set_xalign(0.0);
    position_label.set_wrap(true);
    position_label.add_css_class("potoo-robot-simulator-position");
    position_label.set_margin_start(18);
    position_label.set_margin_end(18);
    panel.append(&position_label);

    let description = gtk::Label::new(Some(tr(
        language,
        "A posição do robô acompanha a execução e a depuração.",
    )));
    description.set_xalign(0.0);
    description.set_wrap(true);
    description.add_css_class("potoo-muted");
    description.set_margin_start(18);
    description.set_margin_end(18);
    panel.append(&description);

    let footer_separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    footer_separator.set_margin_start(18);
    footer_separator.set_margin_end(18);
    panel.append(&footer_separator);

    let footer = gtk::Label::new(Some(tr(
        language,
        "Painel disponível para linguagens com ambiente de robô.",
    )));
    footer.set_xalign(0.0);
    footer.set_wrap(true);
    footer.add_css_class("potoo-muted");
    footer.set_margin_start(18);
    footer.set_margin_end(18);
    footer.set_margin_bottom(14);
    panel.append(&footer);

    RobotSimulatorUi {
        panel,
        drawing_area,
        world,
        position_label,
        reset_button,
        configure_button,
    }
}

fn show_robot_configuration(
    button: &gtk::Button,
    language: UiLanguage,
    world: RobotWorld,
    sender: ComponentSender<MainWindow>,
) {
    let dialog = gtk::Window::builder()
        .title(tr(language, "Configurações"))
        .modal(true)
        .build();
    if let Some(parent) = button.root().and_downcast::<gtk::Window>() {
        dialog.set_transient_for(Some(&parent));
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    dialog.set_child(Some(&content));
    content.set_spacing(8);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let grid = gtk::Grid::new();
    grid.set_row_spacing(6);
    grid.set_column_spacing(12);
    content.append(&grid);
    let (rows, columns) = world.dimensions();
    let (initial_row, initial_column) = world.initial_position();
    let spin = |value: usize| {
        let field =
            gtk::SpinButton::with_range(1.0, crate::features::robot::MAX_GRID_SIZE as f64, 1.0);
        field.set_value(value as f64);
        field
    };
    let rows_field = spin(rows);
    let columns_field = spin(columns);
    let row_field = spin(initial_row + 1);
    let column_field = spin(initial_column + 1);
    for (index, (label, field)) in [
        ("Linha", &rows_field),
        ("Coluna", &columns_field),
        ("Linha", &row_field),
        ("Coluna", &column_field),
    ]
    .into_iter()
    .enumerate()
    {
        let label = gtk::Label::new(Some(tr(language, label)));
        label.set_xalign(0.0);
        let row = [1, 2, 4, 5][index];
        grid.attach(&label, 0, row, 1, 1);
        grid.attach(field, 1, row, 1, 1);
    }
    // Separate the grid dimensions from the starting coordinates.
    let heading = gtk::Label::new(Some(tr(language, "Posição inicial")));
    heading.set_xalign(0.0);
    grid.attach(&heading, 0, 3, 2, 1);
    let dimensions = gtk::Label::new(Some(tr(language, "dimensões")));
    dimensions.set_xalign(0.0);
    grid.attach(&dimensions, 0, 0, 2, 1);
    let direction_label = gtk::Label::new(Some(tr(language, "Direção")));
    direction_label.set_xalign(0.0);
    let directions = gtk::DropDown::from_strings(&[
        tr(language, "Norte"),
        tr(language, "Leste"),
        tr(language, "Sul"),
        tr(language, "Oeste"),
    ]);
    directions.set_selected(match world.initial_facing() {
        RobotFacing::North => 0,
        RobotFacing::East => 1,
        RobotFacing::South => 2,
        RobotFacing::West => 3,
    });
    grid.attach(&direction_label, 0, 6, 1, 1);
    grid.attach(&directions, 1, 6, 1, 1);
    let obstacles_label = gtk::Label::new(Some(tr(
        language,
        "Obstáculos (linha,coluna separados por espaços)",
    )));
    obstacles_label.set_xalign(0.0);
    content.append(&obstacles_label);
    let obstacles = gtk::Entry::new();
    let mut coordinates = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            if world.is_obstacle(row, column) {
                coordinates.push(format!("{},{}", row + 1, column + 1));
            }
        }
    }
    obstacles.set_text(&coordinates.join(" "));
    content.append(&obstacles);
    let error = gtk::Label::new(None);
    error.set_wrap(true);
    error.set_xalign(0.0);
    content.append(&error);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label(tr(language, "Cancelar"));
    let apply = gtk::Button::with_label(tr(language, "Aplicar"));
    actions.append(&cancel);
    actions.append(&apply);
    content.append(&actions);
    let weak_dialog = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = weak_dialog.upgrade() {
            dialog.close();
        }
    });
    let weak_dialog = dialog.downgrade();
    apply.connect_clicked(move |_| {
        let parsed = parse_obstacles(obstacles.text().as_str()).and_then(|obstacles| {
            RobotWorld::new(
                rows_field.value_as_int() as usize,
                columns_field.value_as_int() as usize,
                row_field.value_as_int() as usize - 1,
                column_field.value_as_int() as usize - 1,
                match directions.selected() {
                    0 => RobotFacing::North,
                    1 => RobotFacing::East,
                    2 => RobotFacing::South,
                    3 => RobotFacing::West,
                    _ => return None,
                },
                &obstacles,
            )
            .ok()
        });
        if let Some(world) = parsed {
            sender.input(MainWindowMsg::ConfigureRobotWorld(world));
        } else {
            error.set_text(tr(
                language,
                "Confira as dimensões e as posições dos obstáculos.",
            ));
            return;
        }
        if let Some(dialog) = weak_dialog.upgrade() {
            dialog.close();
        }
    });
    dialog.present();
}

fn parse_obstacles(text: &str) -> Option<Vec<(usize, usize)>> {
    text.split_whitespace()
        .map(|pair| {
            let (row, column) = pair.split_once(',')?;
            Some((
                row.parse::<usize>().ok()?.checked_sub(1)?,
                column.parse::<usize>().ok()?.checked_sub(1)?,
            ))
        })
        .collect()
}

pub(crate) fn robot_position_text(language: UiLanguage, world: RobotWorld) -> String {
    let (row, column) = (world.row() + 1, world.column() + 1);
    let facing = tr(
        language,
        match world.facing() {
            RobotFacing::North => "Norte",
            RobotFacing::East => "Leste",
            RobotFacing::South => "Sul",
            RobotFacing::West => "Oeste",
        },
    );
    let (rows, columns) = world.dimensions();
    format!(
        "{rows} × {columns} · {} {row} · {} {column} · {} {facing}",
        tr(language, "Linha"),
        tr(language, "Coluna"),
        tr(language, "Direção")
    )
}

fn draw_robot_world(
    area: &gtk::DrawingArea,
    context: &gtk::cairo::Context,
    width: i32,
    height: i32,
    world: RobotWorld,
) {
    let side = f64::from(width.min(height)).min(220.0) - 12.0;
    if side <= 0.0 {
        return;
    }
    let (rows, columns) = world.dimensions();
    let cell = side / rows.max(columns) as f64;
    let left = (f64::from(width) - cell * columns as f64) / 2.0;
    let top = (f64::from(height) - cell * rows as f64) / 2.0;
    let foreground = area.color();
    let (red, green, blue) = (
        f64::from(foreground.red()),
        f64::from(foreground.green()),
        f64::from(foreground.blue()),
    );

    for row in 0..rows {
        for column in 0..columns {
            if world.is_obstacle(row, column) {
                let x = left + column as f64 * cell;
                let y = top + row as f64 * cell;
                context.set_source_rgba(red, green, blue, 0.36);
                context.rectangle(x + 1.0, y + 1.0, cell - 2.0, cell - 2.0);
                let _ = context.fill();
            }
        }
    }

    context.set_source_rgb(0.08, 0.64, 0.40);
    let (goal_row, goal_column) = world.goal();
    {
        context.arc(
            left + (goal_column as f64 + 0.5) * cell,
            top + (goal_row as f64 + 0.5) * cell,
            (cell * 0.16).max(3.0),
            0.0,
            std::f64::consts::TAU,
        );
        let _ = context.fill();
    }

    context.set_source_rgba(red, green, blue, 0.26);
    context.set_line_width(1.0);
    for index in 0..=columns {
        let offset = index as f64 * cell;
        context.move_to(left + offset, top);
        context.line_to(left + offset, top + rows as f64 * cell);
    }
    for index in 0..=rows {
        let offset = index as f64 * cell;
        context.move_to(left, top + offset);
        context.line_to(left + columns as f64 * cell, top + offset);
    }
    let _ = context.stroke();

    let center_x = left + (world.column() as f64 + 0.5) * cell;
    let center_y = top + (world.row() as f64 + 0.5) * cell;
    let radius = cell * 0.36;
    context.set_source_rgb(0.08, 0.64, 0.40);
    context.arc(center_x, center_y, radius, 0.0, std::f64::consts::TAU);
    let _ = context.fill();
    let (tip, rear_left, rear_right) = match world.facing() {
        RobotFacing::North => ((0.0, -0.7), (-0.52, 0.48), (0.52, 0.48)),
        RobotFacing::East => ((0.7, 0.0), (-0.48, -0.52), (-0.48, 0.52)),
        RobotFacing::South => ((0.0, 0.7), (0.52, -0.48), (-0.52, -0.48)),
        RobotFacing::West => ((-0.7, 0.0), (0.48, 0.52), (0.48, -0.52)),
    };
    context.move_to(center_x + tip.0 * radius, center_y + tip.1 * radius);
    context.line_to(
        center_x + rear_left.0 * radius,
        center_y + rear_left.1 * radius,
    );
    context.line_to(
        center_x + rear_right.0 * radius,
        center_y + rear_right.1 * radius,
    );
    context.close_path();
    context.set_source_rgb(1.0, 1.0, 1.0);
    let _ = context.fill();
}

#[cfg(test)]
mod tests {
    use super::parse_obstacles;

    #[test]
    fn robot_configuration_coordinates_are_one_based() {
        assert_eq!(parse_obstacles(""), Some(vec![]));
        assert_eq!(parse_obstacles("1,2  3,4"), Some(vec![(0, 1), (2, 3)]));
        for invalid in ["0,1", "1,0", "1", "1,2,3", "x,2"] {
            assert_eq!(parse_obstacles(invalid), None);
        }
    }
}
