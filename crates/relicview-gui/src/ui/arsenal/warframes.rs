//! Arsenal → Warframes: pick a Prime warframe, see the relics for each part and where
//! to farm them.

use eframe::egui::{self, RichText};
use relicview_core::{
    ChanceSettings, FarmOption, ListOrder, PartPlan, Refinement, RelicOption, Resurgence,
    WarframePlan, WarframeSummary,
};

use crate::ui::chance_picker;
use crate::ui::format;
use crate::ui::list_order::{self, SourceGroup};
use crate::ui::nav::Nav;
use crate::ui::tasks::Tasks;
use crate::ui::theme;

/// Shown for Prime Legends warframes (see `relicview_core::plan::PRIME_LEGENDS_PLANET`).
const PRIME_LEGENDS_NOTE: &str = "Prime Legends: permanently unvaulted. Its relics drop \
    on Perita, and Varzia sells it for Regal Aya.";

#[derive(Default)]
pub struct WarframesPage {
    list: Vec<WarframeSummary>,
    /// Just the names, for linking from other pages.
    pub names: Vec<String>,
    filter: String,
    pub hide_vaulted: bool,
    /// The "Sort" dropdown.
    pub order: ListOrder,
    pub selected: Option<String>,
    plan: Option<WarframePlan>,
    loading: bool,
    error: Option<String>,
    /// Name from `--warframe` or another page, selected once the list has loaded.
    pending: Option<String>,
    /// Current Prime Resurgence: its warframes are shown in gold.
    pub resurgence: Option<Resurgence>,
}

impl WarframesPage {
    pub fn with_pending(name: Option<String>) -> Self {
        Self {
            pending: name,
            ..Default::default()
        }
    }

    pub fn on_list(&mut self, list: Vec<WarframeSummary>, tasks: &Tasks) {
        self.names = list.iter().map(|w| w.name.clone()).collect();
        self.list = list;
        if let Some(sel) = &self.selected
            && !self.names.contains(sel)
        {
            self.selected = None;
            self.plan = None;
        }
        if let Some(name) = self.pending.take() {
            self.select(&name, tasks);
        }
    }

    pub fn on_plan(&mut self, warframe: String, result: anyhow::Result<WarframePlan>) {
        // Ignore answers for a warframe that is no longer selected.
        if self.selected.as_ref() != Some(&warframe) {
            return;
        }
        self.loading = false;
        match result {
            Ok(plan) => {
                self.plan = Some(plan);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    /// Select a warframe by name ("volt", "Volt Prime"). Waits for the list if needed.
    pub fn select(&mut self, name: &str, tasks: &Tasks) {
        if self.list.is_empty() {
            self.pending = Some(name.to_owned());
            return;
        }
        let wanted = normalize(name);
        let Some(found) = self.names.iter().find(|n| normalize(n) == wanted).cloned() else {
            self.error = Some(format!("no Prime warframe named `{name}`"));
            return;
        };
        if self.selected.as_ref() == Some(&found) {
            return;
        }
        self.selected = Some(found);
        self.plan = None;
        self.reload(tasks);
    }

    /// Recompute the plan, e.g. after preferences or data changed.
    pub fn reload(&mut self, tasks: &Tasks) {
        if let Some(w) = self.selected.clone() {
            self.loading = true;
            tasks.load_plan(w);
        }
    }

    /// Nothing loading or waiting to be selected (used by the debug screenshot).
    pub fn is_settled(&self) -> bool {
        !self.loading && self.pending.is_none() && (self.selected.is_none() || self.plan.is_some())
    }

    /// `chances` are the chance-settings preferences, changed by the dropdowns in the
    /// header.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        egui::Panel::left("warframe_list")
            .resizable(true)
            .default_size(190.0)
            .show(ui, |ui| self.show_list(ui, tasks));
        egui::CentralPanel::default()
            .show(ui, |ui| self.show_detail(ui, chances))
            .inner
    }

    fn show_list(&mut self, ui: &mut egui::Ui, tasks: &Tasks) {
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter warframes"));
        ui.checkbox(&mut self.hide_vaulted, "Hide vaulted")
            .on_hover_text(
                "Hide Primes with at least one part that no current mission drops a relic for",
            );
        list_order::sort_dropdown(ui, "warframes", &mut self.order);
        ui.add_space(4.0);
        let filter = self.filter.trim().to_lowercase();
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if self.list.is_empty() {
                    ui.weak("No warframes yet. Drop data is downloading…");
                }
                let resurgence = self.resurgence.as_ref();
                let mut visible: Vec<&WarframeSummary> = self
                    .list
                    .iter()
                    .filter(|w| {
                        let hidden =
                            self.hide_vaulted && self.source_group(w) == SourceGroup::Vaulted;
                        !hidden && w.name.to_lowercase().contains(&filter)
                    })
                    .collect();
                visible.sort_by_cached_key(|w| {
                    list_order::sort_key(self.order, &w.name, self.source_group(w))
                });
                for w in visible {
                    let selected = self.selected.as_ref() == Some(&w.name);
                    let group = self.source_group(w);
                    let text = group.styled_name(ui, &w.name);
                    let mut resp = ui.selectable_label(selected, text);
                    if let Some(r) = resurgence.filter(|_| group == SourceGroup::PrimeResurgence) {
                        resp = resp.on_hover_text(format!(
                            "In Prime Resurgence until {}",
                            format::local_time(r.expiry)
                        ));
                    } else if group == SourceGroup::PrimeLegends {
                        resp = resp.on_hover_text(PRIME_LEGENDS_NOTE);
                    } else if group == SourceGroup::Vaulted {
                        resp = resp.on_hover_text(format!(
                            "Vaulted: {} of {} parts farmable",
                            w.farmable_parts, w.total_parts
                        ));
                    }
                    if resp.clicked() && !selected {
                        clicked = Some(w.name.clone());
                    }
                }
            });
        if let Some(name) = clicked {
            self.select(&name, tasks);
        }
    }

    fn show_detail(&self, ui: &mut egui::Ui, chances: &mut ChanceSettings) -> Option<Nav> {
        let Some(name) = &self.selected else {
            ui.centered_and_justified(|ui| ui.weak("Select a warframe."));
            return None;
        };
        let group = self
            .list
            .iter()
            .find(|w| &w.name == name)
            .map_or(SourceGroup::Standard, |w| self.source_group(w));
        let highlight = group.highlight();
        ui.horizontal(|ui| {
            match highlight {
                Some(highlight) => {
                    ui.heading(RichText::new(name).color(theme::color(ui, highlight)))
                }
                None => ui.heading(name),
            };
            if self.loading {
                ui.spinner();
            }
            chance_picker::show_at_right(ui, "warframes", chances);
        });
        if group == SourceGroup::PrimeLegends {
            ui.label(RichText::new(PRIME_LEGENDS_NOTE).color(theme::prime_legends(ui)));
        }
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        let mut nav = self.resurgence_banner(ui, name);
        let Some(plan) = self.plan.as_ref().filter(|p| &p.warframe == name) else {
            return nav;
        };
        if plan.preferred_types.is_empty() {
            ui.weak("No preferred mission types set: choose some in Settings to get a preferred mission.");
        } else {
            ui.weak(format!(
                "Preferred mission types: {}",
                plan.preferred_types.join(", ")
            ));
        }
        ui.weak(chance_picker::chances_note(&plan.chances));
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for part in &plan.parts {
                    nav = show_part(ui, plan, part, self.resurgence.as_ref()).or(nav.take());
                    ui.add_space(8.0);
                }
            });
        nav
    }
}

impl WarframesPage {
    /// Where a warframe comes from, which decides its color and its place when sorting
    /// by Source.
    fn source_group(&self, w: &WarframeSummary) -> SourceGroup {
        let in_resurgence = self
            .resurgence
            .as_ref()
            .is_some_and(|r| r.has_warframe(&w.name));
        SourceGroup::of(in_resurgence, w.prime_legends, w.vaulted())
    }

    /// Gold banner if `name` is in the current Prime Resurgence; for other vaulted Primes,
    /// when they were last in it.
    fn resurgence_banner(&self, ui: &mut egui::Ui, name: &str) -> Option<Nav> {
        let gold = theme::resurgence(ui);
        let r = self.resurgence.as_ref()?;
        if !r.has_warframe(name) {
            let vaulted = self.list.iter().any(|w| w.name == name && w.vaulted());
            if vaulted {
                match r.last_seen.get(name) {
                    Some(t) => ui.weak(format!(
                        "Last in Prime Resurgence: ended {}",
                        format::local_date(*t)
                    )),
                    None => ui.weak("Not in Prime Resurgence since its history began (2022)."),
                };
            }
            return None;
        }
        let mut nav = None;
        egui::Frame::group(ui.style())
            .stroke(egui::Stroke::new(1.5, gold))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!(
                        "In Prime Resurgence until {}",
                        format::local_time(r.expiry)
                    ))
                    .color(gold)
                    .strong(),
                );
                ui.label(format!(
                    "Buy it from Varzia at {} with Regal Aya, or open the relics she sells for \
                     Aya{}",
                    r.location,
                    if r.relics.is_empty() { "." } else { ":" }
                ));
                ui.horizontal_wrapped(|ui| {
                    for relic in &r.relics {
                        if ui.link(RichText::new(relic).color(gold)).clicked() {
                            nav = Some(Nav::Relic(relic.clone()));
                        }
                    }
                });
            });
        ui.add_space(4.0);
        nav
    }
}

/// "volt", "Volt Prime", " VOLT " -> "volt"
fn normalize(name: &str) -> String {
    let n = name.trim().to_lowercase();
    n.strip_suffix(" prime").unwrap_or(&n).to_owned()
}

/// One part of `plan`: its ideal and preferred farm, and the relics that contain it.
fn show_part(
    ui: &mut egui::Ui,
    plan: &WarframePlan,
    part: &PartPlan,
    resurgence: Option<&Resurgence>,
) -> Option<Nav> {
    let refinement = plan.chances.refinement;
    let has_prefs = !plan.preferred_types.is_empty();
    let in_resurgence: Vec<&str> = part
        .relics
        .iter()
        .filter(|r| resurgence.is_some_and(|res| res.has_relic(&r.relic)))
        .map(|r| r.relic.as_str())
        .collect();
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(&part.part).size(17.0).strong());
        egui::Grid::new(("best", &part.item))
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                ui.strong("Ideal");
                if part.ideal.is_none() && !in_resurgence.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "Vaulted, but in Prime Resurgence: {}",
                            in_resurgence.join(", ")
                        ))
                        .color(theme::resurgence(ui)),
                    );
                } else {
                    farm_line(
                        ui,
                        part.ideal.as_ref(),
                        part,
                        refinement,
                        "All relics for this part are vaulted.",
                    );
                }
                ui.end_row();
                ui.strong("Preferred");
                let missing = if has_prefs {
                    "None of your preferred mission types drop these relics."
                } else {
                    "Set preferred mission types in Settings."
                };
                farm_line(ui, part.preferred.as_ref(), part, refinement, missing);
                ui.end_row();
            });
        ui.add_space(4.0);
        egui::CollapsingHeader::new(format!("Relics ({})", part.relics.len()))
            .id_salt(("relics", &part.item))
            .default_open(true)
            .show(ui, |ui| relic_table(ui, part, refinement, resurgence))
            .body_returned
            .flatten()
    })
    .inner
}

fn farm_line(
    ui: &mut egui::Ui,
    farm: Option<&FarmOption>,
    part: &PartPlan,
    refinement: Refinement,
    missing: &str,
) {
    match farm {
        Some(f) => {
            let part_chance = part
                .relics
                .iter()
                .find(|r| r.relic == f.relic)
                .map(|r| r.chance);
            ui.label(format!(
                "{} — {} ({} per reward)",
                format::mission(&f.mission),
                f.relic,
                format::percent(f.part_chance)
            ))
            .on_hover_text(format::farm_tooltip(f, part_chance, refinement));
        }
        None => {
            ui.weak(missing);
        }
    }
}

/// The relics containing a part, with the part's chance at the plan's `refinement`.
fn relic_table(
    ui: &mut egui::Ui,
    part: &PartPlan,
    refinement: Refinement,
    resurgence: Option<&Resurgence>,
) -> Option<Nav> {
    egui::Grid::new(("relic_table", &part.item))
        .striped(true)
        .num_columns(5)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            for h in [
                "Relic",
                "Rarity",
                refinement.name(),
                "Ideal mission",
                "Preferred mission",
            ] {
                ui.strong(h);
            }
            ui.end_row();
            let mut nav = None;
            for r in &part.relics {
                nav = relic_row(ui, r, resurgence).or(nav);
                ui.end_row();
            }
            nav
        })
        .inner
}

fn relic_row(ui: &mut egui::Ui, r: &RelicOption, resurgence: Option<&Resurgence>) -> Option<Nav> {
    let resurgence = resurgence.filter(|res| res.has_relic(&r.relic));
    let gold = theme::resurgence(ui);
    let text = |s: String| {
        if r.vaulted {
            RichText::new(s).weak()
        } else {
            RichText::new(s)
        }
    };
    let name = if resurgence.is_some() {
        RichText::new(&r.relic).color(gold).strong()
    } else if r.vaulted {
        RichText::new(&r.relic).weak()
    } else {
        RichText::new(&r.relic).strong()
    };
    let nav = ui
        .link(name)
        .on_hover_text("Open in Relics")
        .clicked()
        .then(|| Nav::Relic(r.relic.clone()));
    ui.label(text(r.rarity.clone()));
    ui.label(text(format::percent(r.chance)));
    if let Some(res) = resurgence.filter(|_| r.vaulted) {
        ui.label(RichText::new("Prime Resurgence").color(gold))
            .on_hover_text(format!(
                "Vaulted, but sold by Varzia until {}",
                format::local_time(res.expiry)
            ));
        ui.weak("—");
        return nav;
    }
    if r.vaulted {
        ui.weak("Vaulted")
            .on_hover_text("No current mission drops this relic.");
        ui.weak("—");
        return nav;
    }
    for m in [&r.ideal, &r.preferred] {
        match m {
            Some(m) => {
                ui.label(format!(
                    "{} ({})",
                    format::mission(m),
                    format::percent(m.relic_chance)
                ))
                .on_hover_text(format!(
                    "{} chance per reward that it's this relic\n\n{}",
                    format::percent(m.relic_chance),
                    format::mission_hint(m)
                ));
            }
            None => {
                ui.weak("—");
            }
        }
    }
    nav
}
