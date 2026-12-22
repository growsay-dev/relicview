//! Free-text search of the live drop API.

use eframe::egui;
use relicview_core::{DropEntry, SearchResult, Source};

use super::tasks::{Event, Tasks};

#[derive(Default)]
pub struct SearchPage {
    query: String,
    results: Vec<DropEntry>,
    status: String,
    busy: bool,
}

impl SearchPage {
    pub fn on_result(&mut self, result: anyhow::Result<SearchResult>) {
        self.busy = false;
        match result {
            Ok(SearchResult { drops, source }) => {
                self.status = match source {
                    Source::Live => format!("{} results", drops.len()),
                    Source::Cache { reason } => {
                        format!("{} cached results (offline: {reason})", drops.len())
                    }
                };
                self.results = drops;
            }
            Err(e) => self.status = format!("Error: {e:#}"),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, tasks: &Tasks) {
        ui.heading("Search");
        ui.label("Search every drop table by relic, item or mission name.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let field = ui.text_edit_singleline(&mut self.query);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let clicked = ui
                .add_enabled(!self.busy, egui::Button::new("Search"))
                .clicked();
            let query = self.query.trim().to_owned();
            if (enter || clicked) && !self.busy && !query.is_empty() {
                self.busy = true;
                self.status = format!("Searching for \"{query}\"…");
                tasks.run(|s| async move { Event::Search(s.search(&query).await) });
            }
            if self.busy {
                ui.spinner();
            }
        });
        ui.label(&self.status);
        ui.separator();

        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("search_results")
                .striped(true)
                .num_columns(4)
                .show(ui, |ui| {
                    ui.strong("Place");
                    ui.strong("Item");
                    ui.strong("Rarity");
                    ui.strong("Chance");
                    ui.end_row();
                    for d in &self.results {
                        ui.label(&d.place);
                        ui.label(&d.item);
                        ui.label(d.rarity.as_deref().unwrap_or("-"));
                        ui.label(format!("{:.2}%", d.chance));
                        ui.end_row();
                    }
                });
        });
    }
}
