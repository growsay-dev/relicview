//! Relics page: pick a relic, see everything inside it and where to farm it.

use std::collections::BTreeMap;

use eframe::egui::{self, RichText};
use relicview_core::plan::{part_label, prime_of_part};
use relicview_core::{
    ChanceSettings, ListOrder, PrimeKind, Refinement, RelicDetail, RelicSummary, Resurgence,
};

use super::chance_picker;
use super::format;
use super::images;
use super::list_order::{self, SourceGroup};
use super::nav::Nav;
use super::sections;
use super::tasks::Tasks;
use super::theme;

/// Shown for Prime Legends relics (see `relicview_core::plan::PRIME_LEGENDS_PLANET`).
const PRIME_LEGENDS_NOTE: &str = "Prime Legends relic: it drops on Perita.";

/// Icon sizes, in points.
const LIST_ICON_SIZE: f32 = 26.0;
const HEADING_ICON_SIZE: f32 = 52.0;
const CONTENTS_ICON_SIZE: f32 = 30.0;

/// Text sizes next to the icons, a little bigger than normal text so the two line up.
const ICON_ROW_TEXT_SIZE: f32 = 15.0;
const HEADING_TEXT_SIZE: f32 = 24.0;

/// One row of the relic list.
struct ListEntry<'a> {
    name: &'a str,
    group: SourceGroup,
}

#[derive(Default)]
pub struct RelicsPage {
    pub list: Vec<RelicSummary>,
    filter: String,
    pub hide_vaulted: bool,
    /// The "Sort" dropdown.
    pub order: ListOrder,
    pub selected: Option<String>,
    detail: Option<RelicDetail>,
    loading: bool,
    error: Option<String>,
    /// Name from `--relic` or another page, selected once the list has loaded.
    pending: Option<String>,
    /// Current Prime Resurgence: its relics are shown in gold.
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

    fn source_group(&self, relic: &RelicSummary) -> SourceGroup {
        let in_resurgence = self
            .resurgence
            .as_ref()
            .is_some_and(|r| r.has_relic(&relic.name));
        SourceGroup::of(in_resurgence, relic.prime_legends, relic.vaulted)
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
        primes: &BTreeMap<String, PrimeKind>,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        egui::Panel::left("relic_list")
            .resizable(true)
            .default_size(190.0)
            .show(ui, |ui| self.show_list(ui, tasks, chances.refinement));
        egui::CentralPanel::default()
            .show(ui, |ui| self.show_detail(ui, tasks, primes, chances))
            .inner
    }

    /// `refinement` picks which relic icons to show.
    fn show_list(&mut self, ui: &mut egui::Ui, tasks: &Tasks, refinement: Refinement) {
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter relics"));
        ui.checkbox(&mut self.hide_vaulted, "Hide vaulted");
        list_order::sort_dropdown(ui, "relics", &mut self.order);
        ui.add_space(4.0);
        let filter = self.filter.trim().to_lowercase();
        let matches = |name: &str| name.to_lowercase().contains(&filter);

        let mut visible: Vec<ListEntry> = self
            .list
            .iter()
            .map(|r| ListEntry {
                name: &r.name,
                group: self.source_group(r),
            })
            .filter(|e| {
                let hidden = self.hide_vaulted && e.group == SourceGroup::Vaulted;
                !hidden && matches(e.name)
            })
            .collect();
        visible.sort_by_cached_key(|e| list_order::sort_key(self.order, e.name, e.group));

        let until = self
            .resurgence
            .as_ref()
            .map(|r| format::local_time(r.expiry));
        let mut clicked = None;
        let row_height = LIST_ICON_SIZE.max(ui.spacing().interact_size.y);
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
                for entry in &visible[range] {
                    let selected = self.selected.as_deref() == Some(entry.name);
                    let text = entry
                        .group
                        .styled_name(ui, entry.name)
                        .size(ICON_ROW_TEXT_SIZE);
                    let resp = ui
                        .horizontal(|ui| {
                            let icon = images::relic_icon_name(entry.name, refinement);
                            let icon = icon.as_deref();
                            if entry.group == SourceGroup::Vaulted {
                                images::show_faded(ui, &tasks.images, icon, LIST_ICON_SIZE);
                            } else {
                                images::show(ui, &tasks.images, icon, LIST_ICON_SIZE);
                            }
                            ui.selectable_label(selected, text)
                        })
                        .inner;
                    let resp = match entry.group {
                        SourceGroup::PrimeResurgence => {
                            let until = until.as_deref().unwrap_or_default();
                            resp.on_hover_text(format!(
                                "Prime Resurgence: sold by Varzia until {until}"
                            ))
                        }
                        SourceGroup::PrimeLegends => resp.on_hover_text(PRIME_LEGENDS_NOTE),
                        SourceGroup::Vaulted => resp.on_hover_text("Vaulted"),
                        SourceGroup::Standard => resp,
                    };
                    if resp.clicked() && !selected {
                        clicked = Some(entry.name.to_owned());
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
        tasks: &Tasks,
        primes: &BTreeMap<String, PrimeKind>,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        let Some(name) = &self.selected else {
            ui.centered_and_justified(|ui| ui.weak("Select a relic."));
            return None;
        };
        let resurgence = self.resurgence.as_ref().filter(|r| r.has_relic(name));
        let gold = theme::resurgence(ui);
        let group = self
            .list
            .iter()
            .find(|r| &r.name == name)
            .map_or(SourceGroup::Standard, |r| self.source_group(r));
        ui.horizontal(|ui| {
            let icon = images::relic_icon_name(name, chances.refinement);
            images::show(ui, &tasks.images, icon.as_deref(), HEADING_ICON_SIZE);
            ui.heading(group.styled_name(ui, name).size(HEADING_TEXT_SIZE));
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
        if group == SourceGroup::PrimeLegends {
            ui.label(RichText::new(PRIME_LEGENDS_NOTE).color(theme::prime_legends(ui)));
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
                        // As tall as the icons, so every cell is centered beside them.
                        .min_row_height(CONTENTS_ICON_SIZE)
                        // The icons have a column of their own (see `item_cells`).
                        .num_columns(7)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            ui.label(""); // above the icons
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
                                if let Some(clicked) = item_cells(ui, tasks, &item.item, primes) {
                                    nav = Some(clicked);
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
                        let title = RichText::new(format!("Where to farm ({})", d.sources.len()))
                            .size(17.0)
                            .strong();
                        sections::expandable(ui, title, "relic_sources").show(ui, |ui| {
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

/// The icon and Item cells of the contents table. The icon gets its own grid column, so
/// the grid centers it and every text cell of the row the same way. A part of a Prime in
/// the Arsenal (`primes`) gets its icon and links to that Prime; anything else is plain
/// text (with the icon's space kept, so names line up). Returns the Prime to open if the
/// link was clicked.
fn item_cells(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    item: &str,
    primes: &BTreeMap<String, PrimeKind>,
) -> Option<Nav> {
    let prime = prime_of_part(item).filter(|p| primes.contains_key(p));
    let icon = prime.as_ref().and_then(|p| {
        let part = part_label(p, item)?;
        tasks.images.part_icon_name(p, part)
    });
    images::show(ui, &tasks.images, icon.as_deref(), CONTENTS_ICON_SIZE);
    match prime {
        Some(p) => ui
            .link(RichText::new(item).size(ICON_ROW_TEXT_SIZE))
            .on_hover_text(format!("Open {p}"))
            .clicked()
            .then_some(Nav::Prime(p)),
        None => {
            ui.label(RichText::new(item).size(ICON_ROW_TEXT_SIZE));
            None
        }
    }
}

/// "axi a6", "Axi A6 Relic" -> "axi a6"
fn normalize(name: &str) -> String {
    let n = name.trim().to_lowercase();
    n.strip_suffix(" relic").unwrap_or(&n).trim().to_owned()
}
