//! Expandable sections, like "Relics (6)" on Arsenal pages and "Where to farm" on relic
//! pages. Whether they start opened or closed is a setting (Settings → Layout).

use eframe::egui::{self, Id, WidgetText};
use relicview_core::Preferences;

fn start_open_id() -> Id {
    Id::unique("relicview_sections_start_open")
}

/// Make the saved setting available to the pages. Call once per frame, before drawing.
pub fn apply(ctx: &egui::Context, prefs: &Preferences) {
    ctx.data_mut(|d| d.insert_temp(start_open_id(), prefs.sections_start_open));
}

/// An expandable section titled `title`. `id` must be unique on the page.
///
/// egui remembers each section's state once it has been shown, which would stop a
/// change of the setting from reaching sections already seen. So the setting is part of
/// the section's identity: changing it gives every section a fresh state that starts the
/// new way.
pub fn expandable(
    ui: &egui::Ui,
    title: impl Into<WidgetText>,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> egui::CollapsingHeader<'static> {
    let start_open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(start_open_id()))
        .unwrap_or(true);
    egui::CollapsingHeader::new(title)
        .id_salt((id, start_open))
        .default_open(start_open)
}
