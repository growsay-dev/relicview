//! The long lists on the left of the Relics and Resources pages: a scrolling list with
//! an icon on every row.

use eframe::egui;

/// A scrolling list of `rows` one-line rows, each with an icon `icon_size` tall.
/// `add_row(ui, index)` adds row `index`. `empty_note`, if given, is shown above the
/// rows, e.g. while the list is still downloading.
///
/// Only the rows in view are laid out, so a list of hundreds stays fast (the Relics list
/// has about 800). For that every row must stay one line high, so long names are cut
/// with "…".
pub fn show(
    ui: &mut egui::Ui,
    icon_size: f32,
    rows: usize,
    empty_note: Option<&str>,
    mut add_row: impl FnMut(&mut egui::Ui, usize),
) {
    let row_height = icon_size.max(ui.spacing().interact_size.y);
    // auto_shrink(false): fill the panel, so the scrollbar sits at its edge and not over
    // the names.
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show_rows(ui, row_height, rows, |ui, range| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            if let Some(note) = empty_note {
                ui.weak(note);
            }
            for index in range {
                add_row(ui, index);
            }
        });
}
