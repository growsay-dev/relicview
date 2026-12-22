//! Relics page: pick a relic, see everything inside it and where to farm it.

use eframe::egui::{self, RichText};
use relicview_core::plan::warframe_for_part;
use relicview_core::{ChanceSettings, Refinement, RelicDetail, RelicSummary, Resurgence};

use super::chance_picker;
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
    /// Whether the first Resurgence check has finished (for debug screenshots).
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

    pub fn set_resurgence(&mut self, r: Option<Resurgence>) {
        self.resurgence = r;
        self.resurgence_checked = true;
    }

    pub fn resurgence_checked(&self) -> bool {
        self.resurgence_checked
    }

    fn is_resurgence_relic(&self, name: &str) -> bool {
        self.resurgence.as_ref().is_some_and(|r| r.has_relic(name))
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

    /// `chances` are the chance-settings preferences, changed by the dropdowns in the
    /// header.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        warframes: &[String],
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        egui::Panel::left("relic_list")
            .resizable(true)
            .default_size(190.0)
            .show(ui, |ui| self.show_list(ui, tasks));
        egui::CentralPanel::default()
            .show(ui, |ui| self.show_detail(ui, warframes, chances))
            .inner
    }

    fn show_list(&mut self, ui: &mut egui::Ui, tasks: &Tasks) {
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter relics"));
        ui.checkbox(&mut self.hide_vaulted, "Hide vaulted");
        ui.add_space(4.0);
        let filter = self.filter.trim().to_lowercase();
        let matches = |name: &str| name.to_lowercase().contains(&filter);

        // (name, vaulted, in Resurgence). Resurgence relics are listed first and count as
        // available, so Hide vaulted keeps them.
        let mut visible: Vec<(&str, bool, bool)> = self
            .list
            .iter()
            .map(|r| {
                (
                    r.name.as_str(),
                    r.vaulted,
                    self.is_resurgence_relic(&r.name),
                )
            })
            .filter(|&(name, vaulted, res)| {
                !(self.hide_vaulted && vaulted && !res) && matches(name)
            })
            .collect();
        visible.sort_by_key(|&(_, _, res)| !res); // stable: keeps the natural order otherwise

        let gold = theme::resurgence(ui);
        let until = self
            .resurgence
            .as_ref()
            .map(|r| format::local_time(r.expiry));
        let mut clicked = None;
        let row_height = ui.spacing().interact_size.y;
        // show_rows only lays out the visible rows: the list has ~800 relics.
        // auto_shrink(false): fill the panel so the scrollbar sits at its edge, not over the names.
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            row_height,
            visible.len(),
            |ui, range| {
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
                            "Prime Resurgence: sold by Varzia until {until}"
                        ));
                    } else if vaulted {
                        resp = resp.on_hover_text("Vaulted");
                    }
                    if resp.clicked() && !selected {
                        clicked = Some(name.to_owned());
                    }
                }
            },
        );
        if let Some(name) = clicked {
            self.select(&name, tasks);
        }
    }

    fn show_detail(
        &self,
        ui: &mut egui::Ui,
        warframes: &[String],
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        let Some(name) = &self.selected else {
            ui.centered_and_justified(|ui| ui.weak("Select a relic."));
            return None;
        };
        let resurgence = self.resurgence.as_ref().filter(|r| r.has_relic(name));
        let gold = theme::resurgence(ui);
        ui.horizontal(|ui| {
            if resurgence.is_some() {
                ui.heading(RichText::new(name).color(gold));
            } else {
                ui.heading(name);
            }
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
            chance_picker::show_at_right(ui, "relics", chances);
        });
        if let Some(r) = resurgence {
            ui.label(
                RichText::new(format!(
                    "In Prime Resurgence until {}: buy it from Varzia at {} with Aya.",
                    format::local_time(r.expiry),
                    r.location
                ))
                .color(gold),
            );
        }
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
                                Some(m) => ui
                                    .label(format!(
                                        "{} ({} per reward)",
                                        format::mission(m),
                                        format::percent(m.relic_chance)
                                    ))
                                    .on_hover_text(format::mission_hint(m)),
                                None => ui.weak("—"),
                            };
                            ui.end_row();
                            ui.strong("Preferred");
                            match &d.preferred {
                                Some(m) => ui
                                    .label(format!(
                                        "{} ({} per reward)",
                                        format::mission(m),
                                        format::percent(m.relic_chance)
                                    ))
                                    .on_hover_text(format::mission_hint(m)),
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
                    ui.weak(format!(
                        "{} {} is highlighted.",
                        chance_picker::squad_note(d.chances.players()),
                        d.chances.refinement
                    ));
                    let chosen = d.chances.refinement;
                    let highlight = ui.visuals().selection.stroke.color;
                    egui::Grid::new("relic_contents")
                        .striped(true)
                        .num_columns(6)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            ui.strong("Item");
                            ui.strong("Rarity");
                            for refinement in Refinement::ALL {
                                let header = RichText::new(refinement.name()).strong();
                                if refinement == chosen {
                                    ui.label(header.color(highlight));
                                } else {
                                    ui.label(header);
                                }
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
                                for refinement in Refinement::ALL {
                                    let chance = item.chances[refinement.index()];
                                    let text = RichText::new(
                                        chance.map(format::percent).unwrap_or_else(|| "-".into()),
                                    );
                                    if refinement == chosen {
                                        ui.label(text.color(highlight).strong());
                                    } else {
                                        ui.label(text);
                                    }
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
                                        let hint = format::rotation_hint(
                                            &m.game_mode,
                                            m.rotation.as_deref(),
                                        );
                                        let mode_tip = match (
                                            relicview_core::rotations::rules_for(&m.game_mode),
                                            preferred,
                                        ) {
                                            (Some(r), true) => format!(
                                                "{}\nOne of your preferred mission types",
                                                r.summary
                                            ),
                                            (Some(r), false) => r.summary.to_owned(),
                                            (None, true) => {
                                                "One of your preferred mission types".to_owned()
                                            }
                                            (None, false) => String::new(),
                                        };
                                        let mode = ui.label(t(&m.game_mode));
                                        if !mode_tip.is_empty() {
                                            mode.on_hover_text(mode_tip);
                                        }
                                        ui.label(t(m
                                            .rotation
                                            .as_deref()
                                            .unwrap_or("End of mission")))
                                            .on_hover_text(hint);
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
