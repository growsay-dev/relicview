//! Relics page: pick a relic, see everything inside it and where to farm it.

use eframe::egui::{self, RichText};
use relicview_core::plan::warframe_for_part;
use relicview_core::{REFINEMENTS, RelicDetail, RelicSummary};

use super::format;
use super::nav::Nav;
use super::tasks::Tasks;

#[derive(Default)]
pub struct RelicsPage {
    pub list: Vec<RelicSummary>,
    filter: String,
    hide_vaulted: bool,
    pub selected: Option<String>,
    detail: Option<RelicDetail>,
    loading: bool,
    error: Option<String>,
    /// Name from `--relic` or another page, selected once the list has loaded.
    pending: Option<String>,
}

impl RelicsPage {
    pub fn with_pending(name: Option<String>) -> Self {
        Self {
            pending: name,
            ..Default::default()
        }
    }

    pub fn on_list(&mut self, list: Vec<RelicSummary>, tasks: &Tasks) {
        self.list = list;
        if let Some(sel) = &self.selected
            && !self.list.iter().any(|r| &r.name == sel)
        {
            self.selected = None;
            self.detail = None;
        }
        if let Some(name) = self.pending.take() {
            self.select(&name, tasks);
        }
    }

    pub fn on_detail(&mut self, relic: String, result: anyhow::Result<Box<RelicDetail>>) {
        if self.selected.as_ref() != Some(&relic) {
            return;
        }
        self.loading = false;
        match result {
            Ok(d) => {
                self.detail = Some(*d);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    /// Select a relic by name ("axi a6", "Axi A6 Relic"). Waits for the list if needed.
    pub fn select(&mut self, name: &str, tasks: &Tasks) {
        if self.list.is_empty() {
            self.pending = Some(name.to_owned());
            return;
        }
        let wanted = normalize(name);
        let Some(found) = self.list.iter().find(|r| normalize(&r.name) == wanted) else {
            self.error = Some(format!("no relic named `{name}`"));
            return;
        };
        if self.selected.as_ref() == Some(&found.name) {
            return;
        }
        self.selected = Some(found.name.clone());
        self.detail = None;
        self.reload(tasks);
    }

    pub fn reload(&mut self, tasks: &Tasks) {
        if let Some(r) = self.selected.clone() {
            self.loading = true;
            tasks.load_relic(r);
        }
    }

    pub fn is_settled(&self) -> bool {
        !self.loading
            && self.pending.is_none()
            && (self.selected.is_none() || self.detail.is_some())
    }

    pub fn show(&mut self, ui: &mut egui::Ui, tasks: &Tasks, warframes: &[String]) -> Option<Nav> {
        egui::Panel::left("relic_list")
            .resizable(true)
            .default_size(190.0)
            .show(ui, |ui| self.show_list(ui, tasks));
        egui::CentralPanel::default()
            .show(ui, |ui| self.show_detail(ui, warframes))
            .inner
    }

    fn show_list(&mut self, ui: &mut egui::Ui, tasks: &Tasks) {
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter relics"));
        ui.checkbox(&mut self.hide_vaulted, "Hide vaulted");
        ui.add_space(4.0);
        let filter = self.filter.trim().to_lowercase();
        let visible: Vec<&RelicSummary> = self
            .list
            .iter()
            .filter(|r| {
                !(self.hide_vaulted && r.vaulted) && r.name.to_lowercase().contains(&filter)
            })
            .collect();
        let mut clicked = None;
        let row_height = ui.spacing().interact_size.y;
        // show_rows only lays out the visible rows: the list has ~800 relics.
        egui::ScrollArea::vertical().show_rows(ui, row_height, visible.len(), |ui, range| {
            if self.list.is_empty() {
                ui.weak("No relics yet. Drop data is downloading…");
            }
            for r in &visible[range] {
                let selected = self.selected.as_ref() == Some(&r.name);
                let text = if r.vaulted {
                    RichText::new(&r.name).weak()
                } else {
                    RichText::new(&r.name)
                };
                let resp = ui.selectable_label(selected, text);
                let resp = if r.vaulted {
                    resp.on_hover_text("Vaulted")
                } else {
                    resp
                };
                if resp.clicked() && !selected {
                    clicked = Some(r.name.clone());
                }
            }
        });
        if let Some(name) = clicked {
            self.select(&name, tasks);
        }
    }

    fn show_detail(&self, ui: &mut egui::Ui, warframes: &[String]) -> Option<Nav> {
        let Some(name) = &self.selected else {
            ui.centered_and_justified(|ui| ui.weak("Select a relic."));
            return None;
        };
        ui.horizontal(|ui| {
            ui.heading(name);
            if let Some(d) = self.detail.as_ref().filter(|d| &d.relic == name) {
                if d.vaulted {
                    ui.weak("Vaulted")
                        .on_hover_text("No current mission drops this relic.");
                } else {
                    ui.label(format!("Farmable from {} missions", d.sources.len()));
                }
            }
            if self.loading {
                ui.spinner();
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        let d = self.detail.as_ref().filter(|d| &d.relic == name)?;
        let mut nav = None;

        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if !d.vaulted {
                    egui::Grid::new("relic_best")
                        .num_columns(2)
                        .spacing([12.0, 2.0])
                        .show(ui, |ui| {
                            ui.strong("Ideal");
                            match &d.ideal {
                                Some(m) => ui.label(format!(
                                    "{} ({} per reward)",
                                    format::mission(m),
                                    format::percent(m.relic_chance)
                                )),
                                None => ui.weak("—"),
                            };
                            ui.end_row();
                            ui.strong("Preferred");
                            match &d.preferred {
                                Some(m) => ui.label(format!(
                                    "{} ({} per reward)",
                                    format::mission(m),
                                    format::percent(m.relic_chance)
                                )),
                                None if d.preferred_types.is_empty() => {
                                    ui.weak("Set preferred mission types in Settings.")
                                }
                                None => {
                                    ui.weak("None of your preferred mission types drop this relic.")
                                }
                            };
                            ui.end_row();
                        });
                    ui.add_space(8.0);
                }

                ui.group(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Contents").size(17.0).strong());
                    egui::Grid::new("relic_contents")
                        .striped(true)
                        .num_columns(6)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            ui.strong("Item");
                            ui.strong("Rarity");
                            for r in REFINEMENTS {
                                ui.strong(r);
                            }
                            ui.end_row();
                            for item in &d.items {
                                match warframe_for_part(&item.item, warframes) {
                                    Some(w) => {
                                        if ui
                                            .link(&item.item)
                                            .on_hover_text(format!("Open {w}"))
                                            .clicked()
                                        {
                                            nav = Some(Nav::Warframe(w.clone()));
                                        }
                                    }
                                    None => {
                                        ui.label(&item.item);
                                    }
                                }
                                ui.label(&item.rarity);
                                for c in item.chances {
                                    ui.label(c.map(format::percent).unwrap_or_else(|| "-".into()));
                                }
                                ui.end_row();
                            }
                        });
                });

                if !d.sources.is_empty() {
                    ui.add_space(8.0);
                    ui.group(|ui| {
                        ui.set_width(ui.available_width());
                        egui::CollapsingHeader::new(
                            RichText::new(format!("Where to farm ({})", d.sources.len()))
                                .size(17.0)
                                .strong(),
                        )
                        .id_salt("relic_sources")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::Grid::new("relic_sources_grid")
                                .striped(true)
                                .num_columns(5)
                                .spacing([16.0, 4.0])
                                .show(ui, |ui| {
                                    for h in ["Mission", "Planet", "Type", "Rotation", "Chance"] {
                                        ui.strong(h);
                                    }
                                    ui.end_row();
                                    for m in &d.sources {
                                        let preferred = d.preferred_types.contains(&m.game_mode);
                                        let t = |s: &str| {
                                            if preferred {
                                                RichText::new(s).strong()
                                            } else {
                                                RichText::new(s)
                                            }
                                        };
                                        ui.label(t(&m.node));
                                        ui.label(t(&m.planet));
                                        let mode = ui.label(t(&m.game_mode));
                                        if preferred {
                                            mode.on_hover_text(
                                                "One of your preferred mission types",
                                            );
                                        }
                                        ui.label(t(m
                                            .rotation
                                            .as_deref()
                                            .unwrap_or("End of mission")));
                                        ui.label(t(&format::percent(m.relic_chance)));
                                        ui.end_row();
                                    }
                                });
                        });
                    });
                }
            });
        nav
    }
}

/// "axi a6", "Axi A6 Relic" -> "axi a6"
fn normalize(name: &str) -> String {
    let n = name.trim().to_lowercase();
    n.strip_suffix(" relic").unwrap_or(&n).trim().to_owned()
}
