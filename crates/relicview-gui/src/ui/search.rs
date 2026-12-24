//! Free-text search of the live drop API.

use eframe::egui::{self, RichText};
use relicview_core::squad::{chance_for_squad, is_relic_place};
use relicview_core::{DropEntry, SearchResult, Source};

use super::chance_picker;
use super::tasks::{Event, Tasks};
use super::theme::{self, ColorRole};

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

    /// `players` is the squad-size preference; it applies to relic rows only.
    pub fn show(&mut self, ui: &mut egui::Ui, tasks: &Tasks, players: &mut u8) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Search")
                    .size(theme::PAGE_TITLE_SIZE)
                    .strong()
                    .color(theme::color(ui, ColorRole::Heading)),
            );
            chance_picker::show_players_at_right(ui, "search", players);
        });
        ui.weak("Search every drop table by relic, item or mission name.");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("e.g. Volt Prime, Axi A25, Neurodes")
                    .desired_width(320.0),
            );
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
        ui.add_space(4.0);
        ui.label(&self.status);
        if self.results.iter().any(|d| is_relic_place(&d.place)) {
            ui.weak(format!(
                "Relic rows: {} Mission rows are per reward.",
                chance_picker::squad_note(*players)
            ));
        }
        ui.add_space(8.0);
        if self.results.is_empty() {
            return;
        }

        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            theme::card(ui, |ui| {
                let chance_color = theme::color(ui, ColorRole::Chance);
                egui::Grid::new("search_results")
                    .striped(true)
                    .num_columns(4)
                    .spacing([20.0, 4.0])
                    .show(ui, |ui| {
                        ui.strong("Place");
                        ui.strong("Item");
                        ui.strong("Rarity");
                        ui.strong("Chance");
                        ui.end_row();
                        for d in &self.results {
                            match theme::tier(ui, &d.place) {
                                Some(color) => ui.label(RichText::new(&d.place).color(color)),
                                None => ui.label(&d.place),
                            };
                            ui.strong(&d.item);
                            let rarity = d.rarity.as_deref().unwrap_or("-");
                            match theme::rarity(ui, rarity) {
                                Some(color) => ui.label(RichText::new(rarity).color(color)),
                                None => ui.weak(rarity),
                            };
                            if is_relic_place(&d.place) {
                                let squad_chance = chance_for_squad(d.chance, *players);
                                let text = format!("{squad_chance:.2}%");
                                ui.label(RichText::new(text).color(chance_color))
                                    .on_hover_text(format!("{:.2}% for one relic", d.chance));
                            } else {
                                let text = format!("{:.2}%", d.chance);
                                ui.label(RichText::new(text).color(chance_color));
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    }
}
