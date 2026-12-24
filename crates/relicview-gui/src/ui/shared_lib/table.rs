//! Tables and label grids, laid out the same way on every page.

use eframe::egui;

/// Space between a table's columns, and between its rows.
const TABLE_SPACING: [f32; 2] = [16.0, 4.0];

/// Space between a label grid's labels and values, and between its rows.
const LABEL_GRID_SPACING: [f32; 2] = [12.0, 4.0];

/// A striped table with a bold header row, one column per header. `body` adds the
/// rows, ending each with `ui.end_row()`, and what it returns is returned.
pub fn show<R>(
    ui: &mut egui::Ui,
    id: impl egui::AsIdSalt,
    headers: &[&str],
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    table(ui, id, headers, None, body)
}

/// [`show`] for a table with an icon in each row: rows are at least `icon_size` tall,
/// so every cell is centered beside the icon. Give the icons' column an empty header.
pub fn show_with_icons<R>(
    ui: &mut egui::Ui,
    id: impl egui::AsIdSalt,
    headers: &[&str],
    icon_size: f32,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    table(ui, id, headers, Some(icon_size), body)
}

fn table<R>(
    ui: &mut egui::Ui,
    id: impl egui::AsIdSalt,
    headers: &[&str],
    min_row_height: Option<f32>,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut grid = egui::Grid::new(id)
        .striped(true)
        .num_columns(headers.len())
        .spacing(TABLE_SPACING);
    if let Some(height) = min_row_height {
        grid = grid.min_row_height(height);
    }
    grid.show(ui, |ui| {
        for header in headers {
            ui.strong(*header);
        }
        ui.end_row();
        body(ui)
    })
    .inner
}

/// Two columns: a label, then its value, e.g. "Ideal" and the best place to farm.
/// `rows` adds them, ending each with `ui.end_row()`.
pub fn label_grid<R>(
    ui: &mut egui::Ui,
    id: impl egui::AsIdSalt,
    rows: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(LABEL_GRID_SPACING)
        .show(ui, rows)
        .inner
}
