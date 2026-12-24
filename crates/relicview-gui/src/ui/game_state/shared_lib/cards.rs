//! How the Game state tabs lay out their cards: titled cards, cards that open and close,
//! and two columns of them on a wide window.

use eframe::egui::{self, RichText, WidgetText};

use crate::ui::shared_lib::sections;
use crate::ui::shared_lib::theme;

/// The width of a "mission type / place" cell, so place names like "Beacon Shield Ring
/// (Venus)" stay on one line.
pub const PLACE_WIDTH: f32 = 240.0;

/// The narrowest a page can be and still get two columns from [`two_columns`].
const TWO_COLUMNS_MIN_WIDTH: f32 = 880.0;

/// Two columns of cards side by side, or one under the other on a narrow window.
pub fn two_columns(
    ui: &mut egui::Ui,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    if ui.available_width() < TWO_COLUMNS_MIN_WIDTH {
        left(ui);
        right(ui);
        return;
    }
    // Columns lay out "justified", which would stretch wrapped text to both edges.
    let plain = egui::Layout::top_down(egui::Align::Min);
    ui.columns_const(|[left_column, right_column]| {
        left_column.with_layout(plain, left);
        right_column.with_layout(plain, right);
    });
}

/// A titled card around one section.
pub fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    section_with(ui, title, None::<String>, body);
}

/// A titled card with a note next to the title, e.g. when it resets
/// ([`when_text`](super::times::when_text)).
/// Plain text notes are in the secondary text color.
pub fn section_with<N: Into<WidgetText>>(
    ui: &mut egui::Ui,
    title: &str,
    note: Option<N>,
    body: impl FnOnce(&mut egui::Ui),
) {
    theme::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::card_title(ui, title));
            if let Some(note) = note {
                note_label(ui, note);
            }
        });
        ui.add_space(4.0);
        body(ui);
    });
}

/// A titled box like [`section_with`] that opens and closes (click the arrow or the
/// title) and remembers how the user left it. `id` names it for that, so it must stay
/// the same between runs even if the title changes (e.g. with the season).
pub fn collapsible_with<N: Into<WidgetText>>(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    note: Option<N>,
    body: impl FnOnce(&mut egui::Ui),
) {
    let title = theme::card_title(ui, title);
    collapsible_card(ui, id, title, note, body);
}

/// [`collapsible_with`] with a title styled by the caller, e.g. in a relic tier's color.
pub fn collapsible_card<N: Into<WidgetText>>(
    ui: &mut egui::Ui,
    id: &str,
    title: RichText,
    note: Option<N>,
    body: impl FnOnce(&mut egui::Ui),
) {
    theme::card(ui, |ui| {
        sections::with_header(
            ui,
            ("game_state", id),
            sections::Start::AsSetting,
            |ui| {
                let title = ui.add(egui::Label::new(title).sense(egui::Sense::click()));
                if let Some(note) = note {
                    note_label(ui, note);
                }
                title
            },
            |ui| {
                ui.add_space(4.0);
                body(ui);
            },
        );
    });
}

/// [`collapsible_with`] without a note, named by its title.
pub fn collapsible(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    collapsible_with(ui, title, title, None::<String>, body);
}

/// A note beside a card's title: plain text in the secondary color, colored text as it is.
fn note_label(ui: &mut egui::Ui, note: impl Into<WidgetText>) {
    match note.into() {
        WidgetText::Text(text) => {
            ui.weak(text);
        }
        colored => {
            ui.label(colored);
        }
    }
}

/// A weak "Nothing right now." style line.
pub fn none_now(ui: &mut egui::Ui, text: &str) {
    ui.weak(text);
}
