//! When something on the Game state page happens: local time and countdown, as one line
//! of text.

use eframe::egui::{self, Color32, RichText, text::LayoutJob};
use jiff::Timestamp;

use crate::ui::shared_lib::format;
use crate::ui::shared_lib::theme::{self, ColorRole};

/// `lead` and "Mon Dec 28, 17:00" in the secondary text color, then "· in 3d 20h" in the
/// countdown color ([`theme::countdown`]): the warning color once it's under an hour.
pub fn when_text(ui: &egui::Ui, lead: &str, at: Timestamp, now: Timestamp) -> LayoutJob {
    let secondary = theme::color(ui, ColorRole::SecondaryText);
    let mut job = LayoutJob::default();
    let mut add = |text: String, color: Color32| {
        RichText::new(text).color(color).append_to(
            &mut job,
            ui.style(),
            egui::FontSelection::Default,
            egui::Align::Center,
        );
    };
    add(format!("{lead}{} · ", format::local_time(at)), secondary);
    add(
        format!("in {}", format::countdown(now, at)),
        theme::countdown(ui, now, at),
    );
    job
}

/// "Ends Mon Dec 28, 17:00 · in 3d 20h" as [`when_text`], or nothing without a time.
pub fn ends(ui: &egui::Ui, at: Option<Timestamp>, now: Timestamp) -> LayoutJob {
    match at {
        Some(at) => when_text(ui, "Ends ", at, now),
        None => LayoutJob::default(),
    }
}
