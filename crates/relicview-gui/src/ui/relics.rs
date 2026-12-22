//! Relics page: pick a relic, see everything inside it and where to farm it.

use eframe::egui::{self, RichText};
use relicview_core::plan::warframe_for_part;
use relicview_core::{REFINEMENTS, RelicDetail, RelicSummary, Resurgence};

use super::format;
use super::nav::Nav;
use super::tasks::Tasks;
use super::theme;

#[derive(Default)]
pub struct RelicsPage {
    pub list: Vec<RelicSummary>,
    filter: String,
    pub hide_vaulted: bool,
    pub selected: Option<String>,
    detail: Option<RelicDetail>,
    loading: bool,
    error: Option<String>,
    /// Name from `--relic` or another page, selected once the list has loaded.
    pending: Option<String>,
    /// Current Prime Resurgence: its relics are listed first, in gold.
    resurgence: Option<Resurgence>,
    /// Whether the first Resurgence check has finished (success or not): until then a
    /// name that isn't a drop-table relic may still be a Resurgence one.
    resurgence_checked: bool,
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

    pub fn set_resurgence(&mut self, r: Option<Resurgence>, tasks: &Tasks) {
        self.resurgence = r;
        self.resurgence_checked = true;
        if let Some(sel) = self.selected.clone()
            && self.list.iter().all(|r| r.name != sel)
            && !self.is_resurgence_relic(&sel)
        {
            self.selected = None;
        }
        if let Some(name) = self.pending.take() {
            self.select(&name, tasks);
        }
    }

    pub fn resurgence_checked(&self) -> bool {
        self.resurgence_checked
    }

    fn is_resurgence_relic(&self, name: &str) -> bool {
        self.resurgence.as_ref().is_some_and(|r| r.has_relic(name))
    }

    /// Select a relic by name ("axi a6", "Axi A6 Relic"). Waits for the list if needed.
    pub fn select(&mut self, name: &str, tasks: &Tasks) {
        let wanted = normalize(name);
        // Resurgence relics aren't in the drop tables and need no loading.
        if let Some(found) = self
            .resurgence
            .as_ref()
            .and_then(|r| r.relics.iter().find(|n| normalize(n) == wanted))
        {
            self.selected = Some(found.clone());
            self.detail = None;
            self.loading = false;
            self.error = None;
            return;
        }
        if self.list.is_empty() {
            self.pending = Some(name.to_owned());
            return;
        }
        let Some(found) = self.list.iter().find(|r| normalize(&r.name) == wanted) else {
            if !self.resurgence_checked {
                self.pending = Some(name.to_owned());
                return;
            }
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
        if let Some(r) = self.selected.clone()
            && !self.is_resurgence_relic(&r)
        {
            self.loading = true;
            tasks.load_relic(r);
        }
    }

    pub fn is_settled(&self) -> bool {
        !self.loading
            && self.pending.is_none()
            && match &self.selected {
                None => true,
                Some(s) => self.detail.is_some() || self.is_resurgence_relic(s),
            }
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
        let matches = |name: &str| name.to_lowercase().contains(&filter);

        // (name, vaulted, in Resurgence): Resurgence relics first.
        let mut visible: Vec<(&str, bool, bool)> = self
            .resurgence
            .iter()
            .flat_map(|r| r.relics.iter())
            .filter(|n| matches(n))
            .map(|n| (n.as_str(), false, true))
            .collect();
        visible.extend(
            self.list
                .iter()
                .filter(|r| !(self.hide_vaulted && r.vaulted) && matches(&r.name))
                .map(|r| (r.name.as_str(), r.vaulted, false)),
        );

        let gold = theme::gold(ui.visuals());
        let until = self
            .resurgence
            .as_ref()
            .map(|r| format::local_time(r.expiry));
        let mut clicked = None;
        let row_height = ui.spacing().interact_size.y;
        // show_rows only lays out the visible rows: the list has ~800 relics.
        egui::ScrollArea::vertical().show_rows(ui, row_height, visible.len(), |ui, range| {
            // Rows must stay one line high for show_rows; long names are cut with "…".
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            if self.list.is_empty() {
                ui.weak("No relics yet. Drop data is downloading…");
            }
            for &(name, vaulted, resurgence) in &visible[range] {
                let selected = self.selected.as_deref() == Some(name);
                let text = if resurgence {
                    RichText::new(name).color(gold)
                } else if vaulted {
                    RichText::new(name).weak()
                } else {
                    RichText::new(name)
                };
                let mut resp = ui.selectable_label(selected, text);
                if resurgence {
                    let until = until.as_deref().unwrap_or_default();
                    resp = resp.on_hover_text(format!(
                        "{name}\nPrime Resurgence relic, sold by Varzia until {until}"
                    ));
                } else if vaulted {
                    resp = resp.on_hover_text("Vaulted");
                }
                if resp.clicked() && !selected {
                    clicked = Some(name.to_owned());
                }
            }
        });
        if let Some(name) = clicked {
            self.select(&name, tasks);
        }
    }

    fn show_resurgence_relic(&self, ui: &mut egui::Ui, name: &str, r: &Resurgence) -> Option<Nav> {
        let gold = theme::gold(ui.visuals());
        ui.heading(RichText::new(name).color(gold));
        ui.label(
            RichText::new(format!(
                "Prime Resurgence until {}",
                format::local_time(r.expiry)
            ))
            .color(gold),
        );
        ui.add_space(6.0);
        ui.label(format!(
            "Sold by Varzia at {} for Aya. Prime Resurgence relics aren't in the public \
             drop tables, so their exact contents can't be shown here; they hold parts of \
             the featured Primes:",
            r.location
        ));
        let mut nav = None;
        ui.horizontal_wrapped(|ui| {
            for w in &r.warframes {
                if ui.link(RichText::new(w).color(gold)).clicked() {
                    nav = Some(Nav::Warframe(w.clone()));
                }
            }
        });
        nav
    }

    fn show_detail(&self, ui: &mut egui::Ui, warframes: &[String]) -> Option<Nav> {
        let Some(name) = &self.selected else {
            ui.centered_and_justified(|ui| ui.weak("Select a relic."));
            return None;
        };
        if let Some(r) = self.resurgence.as_ref().filter(|r| r.has_relic(name)) {
            return self.show_resurgence_relic(ui, name, r);
        }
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
