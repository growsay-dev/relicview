//! One Arsenal tab (Warframes, Primary, Secondary or Melee): pick a Prime, see the relics
//! for each part and where to farm them, and what building it takes.

use eframe::egui::{self, RichText};
use relicview_core::{
    ChanceSettings, FarmOption, ListOrder, PartPlan, PartRecipe, PrimeKind, PrimePlan,
    PrimeSummary, Refinement, RelicOption, ResourceNeed, Resurgence,
};

use crate::ui::chance_picker;
use crate::ui::farming;
use crate::ui::format;
use crate::ui::images;
use crate::ui::list_order::{self, SourceGroup};
use crate::ui::nav::Nav;
use crate::ui::sections;
use crate::ui::tasks::Tasks;
use crate::ui::theme;

/// Picture sizes, in points.
const PORTRAIT_SIZE: f32 = 120.0;
const PART_ICON_SIZE: f32 = 44.0;
const RELIC_ICON_SIZE: f32 = 30.0;
const RESOURCE_ICON_SIZE: f32 = 30.0;

/// Text sizes next to the icons, a little bigger than normal text so the two line up.
const PART_HEADING_TEXT_SIZE: f32 = 20.0;
const RELIC_NAME_TEXT_SIZE: f32 = 15.0;

/// Shown for Prime Legends Primes (see `relicview_core::plan::PRIME_LEGENDS_PLANET`).
/// Varzia sells a Prime Legends warframe for Regal Aya; its weapons only come in its pack,
/// and some weapons (Bronco Prime) aren't in any, so weapons don't mention her.
fn prime_legends_note(kind: PrimeKind) -> &'static str {
    match kind {
        PrimeKind::Warframe => {
            "Prime Legends: permanently unvaulted. Its relics drop on Perita, and Varzia \
             sells it for Regal Aya."
        }
        _ => "Prime Legends: permanently unvaulted. Its relics drop on Perita.",
    }
}

/// The list settings every Arsenal tab shares, saved in the preferences.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct ListSettings {
    /// The "Hide vaulted" checkbox.
    pub hide_vaulted: bool,
    /// The "Sort" dropdown.
    pub order: ListOrder,
}

pub struct PrimesPage {
    /// The kind of Prime this tab lists.
    pub kind: PrimeKind,
    list: Vec<PrimeSummary>,
    filter: String,
    pub selected: Option<String>,
    plan: Option<PrimePlan>,
    loading: bool,
    pub error: Option<String>,
    /// Current Prime Resurgence: its Primes are shown in gold.
    pub resurgence: Option<Resurgence>,
}

impl PrimesPage {
    pub fn new(kind: PrimeKind) -> Self {
        Self {
            kind,
            list: Vec::new(),
            filter: String::new(),
            selected: None,
            plan: None,
            loading: false,
            error: None,
            resurgence: None,
        }
    }

    /// The Primes of this tab's kind, from a list of every Prime.
    pub fn on_list(&mut self, list: &[PrimeSummary]) {
        self.list = list
            .iter()
            .filter(|p| p.kind == self.kind)
            .cloned()
            .collect();
        let still_listed = |name: &String| self.list.iter().any(|p| &p.name == name);
        if self.selected.as_ref().is_some_and(|s| !still_listed(s)) {
            self.selected = None;
            self.plan = None;
        }
    }

    /// The name as listed if this tab lists `name` ("volt" -> "Volt Prime").
    pub fn find(&self, name: &str) -> Option<&str> {
        let wanted = normalize(name);
        self.list
            .iter()
            .find(|p| normalize(&p.name) == wanted)
            .map(|p| p.name.as_str())
    }

    pub fn on_plan(&mut self, prime: String, result: anyhow::Result<PrimePlan>) {
        // Ignore answers for a Prime that is no longer selected.
        if self.selected.as_ref() != Some(&prime) {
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

    /// Select a Prime this tab lists, by its name as listed (see [`Self::find`]).
    pub fn select(&mut self, name: &str, tasks: &Tasks) {
        self.error = None;
        if self.selected.as_deref() == Some(name) {
            return;
        }
        self.selected = Some(name.to_owned());
        self.plan = None;
        self.reload(tasks);
    }

    /// Recompute the plan, e.g. after preferences or data changed.
    pub fn reload(&mut self, tasks: &Tasks) {
        if let Some(prime) = self.selected.clone() {
            self.loading = true;
            tasks.load_plan(prime);
        }
    }

    /// Nothing loading (used by the debug screenshot).
    pub fn is_settled(&self) -> bool {
        !self.loading && (self.selected.is_none() || self.plan.is_some())
    }

    /// `chances` are the chance-settings preferences, changed by the dropdowns in the
    /// header; `settings` are the list settings every tab shares.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        chances: &mut ChanceSettings,
        settings: &mut ListSettings,
    ) -> Option<Nav> {
        // One id for every tab, so the list keeps its width when switching tabs.
        egui::Panel::left("arsenal_list")
            .resizable(true)
            .default_size(190.0)
            .show(ui, |ui| self.show_list(ui, tasks, settings));
        egui::CentralPanel::default()
            .show(ui, |ui| self.show_detail(ui, tasks, chances))
            .inner
    }

    fn show_list(&mut self, ui: &mut egui::Ui, tasks: &Tasks, settings: &mut ListSettings) {
        let plural = plural(self.kind);
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(format!("Filter {plural}")));
        ui.checkbox(&mut settings.hide_vaulted, "Hide vaulted")
            .on_hover_text(
                "Hide Primes with at least one part that no current mission drops a relic for",
            );
        list_order::sort_dropdown(ui, plural, &mut settings.order);
        ui.add_space(4.0);
        let filter = self.filter.trim().to_lowercase();
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if self.list.is_empty() {
                    ui.weak(empty_list_note(self.kind));
                }
                let resurgence = self.resurgence.as_ref();
                let mut visible: Vec<&PrimeSummary> = self
                    .list
                    .iter()
                    .filter(|w| {
                        let hidden =
                            settings.hide_vaulted && self.source_group(w) == SourceGroup::Vaulted;
                        !hidden && w.name.to_lowercase().contains(&filter)
                    })
                    .collect();
                visible.sort_by_cached_key(|w| {
                    list_order::sort_key(settings.order, &w.name, self.source_group(w))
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
                        resp = resp.on_hover_text(prime_legends_note(self.kind));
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

    fn show_detail(
        &self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        let Some(name) = &self.selected else {
            ui.centered_and_justified(|ui| {
                match &self.error {
                    Some(e) => ui.colored_label(ui.visuals().error_fg_color, e),
                    None => ui.weak(format!("Select a {}.", self.kind.description())),
                };
            });
            return None;
        };
        let plan = self.plan.as_ref().filter(|p| &p.name == name);
        let mut nav = None;
        ui.horizontal(|ui| {
            // Brand-new Primes may have no portrait yet; then the header uses the space.
            if let Some(portrait) = tasks.images.portrait_name(name) {
                images::show(ui, &tasks.images, Some(&portrait), PORTRAIT_SIZE);
            }
            ui.vertical(|ui| nav = self.show_header(ui, name, plan, chances));
        });
        let Some(plan) = plan else {
            return nav;
        };
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // A weapon's only recipe is its blueprint's, shown with the Blueprint part;
                // a total would just repeat it.
                let parts_with_recipes = plan.parts.iter().filter(|p| p.recipe.is_some()).count();
                if let Some(total) = &plan.total_recipe
                    && parts_with_recipes > 1
                {
                    nav = show_total(ui, tasks, plan, total).or(nav.take());
                    ui.add_space(8.0);
                }
                for part in &plan.parts {
                    let resurgence = self.resurgence.as_ref();
                    nav = show_part(ui, tasks, plan, part, resurgence).or(nav.take());
                    ui.add_space(8.0);
                }
            });
        nav
    }

    /// Everything next to the portrait: name, dropdowns, notes and the Resurgence banner.
    fn show_header(
        &self,
        ui: &mut egui::Ui,
        name: &str,
        plan: Option<&PrimePlan>,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        let group = self
            .list
            .iter()
            .find(|w| w.name == name)
            .map_or(SourceGroup::Standard, |w| self.source_group(w));
        ui.horizontal(|ui| {
            ui.heading(group.styled_name(ui, name));
            if self.loading {
                ui.spinner();
            }
            chance_picker::show_at_right(ui, plural(self.kind), chances);
        });
        if group == SourceGroup::PrimeLegends {
            let note = prime_legends_note(self.kind);
            ui.label(RichText::new(note).color(theme::prime_legends(ui)));
        }
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        let nav = self.resurgence_banner(ui, name);
        if let Some(plan) = plan {
            if plan.preferred_types.is_empty() {
                ui.weak("No preferred mission types set: choose some in Settings to get a preferred mission.");
            } else {
                ui.weak(format!(
                    "Preferred mission types: {}",
                    plan.preferred_types.join(", ")
                ));
            }
            ui.weak(chance_picker::chances_note(&plan.chances));
        }
        nav
    }
}

impl PrimesPage {
    /// Where a Prime comes from, which decides its color and its place when sorting by
    /// Source.
    fn source_group(&self, w: &PrimeSummary) -> SourceGroup {
        let in_resurgence = self
            .resurgence
            .as_ref()
            .is_some_and(|r| r.has_prime(&w.name));
        SourceGroup::of(in_resurgence, w.prime_legends, w.vaulted())
    }

    /// Gold banner if `name` is in the current Prime Resurgence; for other vaulted
    /// warframes, when they were last in it. (Past rotations are only known by their
    /// warframes, so there's no such line for weapons.)
    fn resurgence_banner(&self, ui: &mut egui::Ui, name: &str) -> Option<Nav> {
        let gold = theme::resurgence(ui);
        let r = self.resurgence.as_ref()?;
        if !r.has_prime(name) {
            let vaulted = self.list.iter().any(|w| w.name == name && w.vaulted());
            if vaulted && self.kind == PrimeKind::Warframe {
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

/// "warframes", "primary weapons", ...
fn plural(kind: PrimeKind) -> &'static str {
    match kind {
        PrimeKind::Warframe => "warframes",
        PrimeKind::Primary => "primary weapons",
        PrimeKind::Secondary => "secondary weapons",
        PrimeKind::Melee => "melee weapons",
    }
}

/// Shown while a tab's list is empty.
fn empty_list_note(kind: PrimeKind) -> &'static str {
    match kind {
        PrimeKind::Warframe => "No warframes yet. Drop data is downloading…",
        // Which Primes are weapons comes from DE's export, downloaded with the recipes.
        _ => {
            "No weapons yet. They're listed once the drop data and crafting recipes have \
              downloaded…"
        }
    }
}

/// One part of `plan`: its ideal and preferred farm, and the relics that contain it.
fn show_part(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    plan: &PrimePlan,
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
        ui.horizontal(|ui| {
            let icon = tasks.images.part_icon_name(&plan.name, &part.part);
            images::show(ui, &tasks.images, icon.as_deref(), PART_ICON_SIZE);
            let heading = RichText::new(&part.part).size(PART_HEADING_TEXT_SIZE);
            ui.label(heading.strong());
            if part.needed > 1 {
                let count = RichText::new(format!("×{}", part.needed)).size(PART_HEADING_TEXT_SIZE);
                ui.label(count).on_hover_text(format!(
                    "{} takes {} of these, so it's farmed {} times.",
                    plan.name, part.needed, part.needed
                ));
            }
        });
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
        let title = format!("Relics ({})", part.relics.len());
        let nav = sections::expandable(ui, title, ("relics", &part.item))
            .show(ui, |ui| {
                relic_table(ui, tasks, part, refinement, resurgence)
            })
            .body_returned
            .flatten();
        if let Some(recipe) = &part.recipe {
            let clicked = show_recipe(ui, tasks, &part.item, recipe, has_prefs);
            return clicked.or(nav);
        }
        nav
    })
    .inner
}

/// The box above the parts: what the whole Prime takes to build, every part's
/// resources and credits added up, with where to farm each resource. Returns the
/// resource to open in the Wiki if one was clicked.
fn show_total(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    plan: &PrimePlan,
    total: &PartRecipe,
) -> Option<Nav> {
    let has_prefs = !plan.preferred_types.is_empty();
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        let heading = RichText::new("All parts").size(PART_HEADING_TEXT_SIZE);
        ui.label(heading.strong());
        ui.weak(format!(
            "Everything the whole {} takes to build: every part's resources and credits added up.",
            plan.kind.description()
        ));
        let id = format!("{} all parts", plan.name);
        show_recipe(ui, tasks, &id, total, has_prefs)
    })
    .inner
}

/// What a recipe takes to build: other Primes it's built from, and resources with where
/// to farm each one (see `relicview_core::resources` for where the farming suggestions
/// come from). `id` tells this table apart from the others on the page, e.g. the part's
/// blueprint name. Returns the Prime or resource to open if one was clicked.
fn show_recipe(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    id: &str,
    recipe: &PartRecipe,
    has_prefs: bool,
) -> Option<Nav> {
    let mut clicked_prime = None;
    for prime in &recipe.other_primes {
        ui.horizontal(|ui| {
            ui.label(format!("Also takes {} ×", prime.count));
            let link = ui.link(RichText::new(&prime.name).strong());
            if link.on_hover_text("Open in Arsenal").clicked() {
                clicked_prime = Some(Nav::Prime(prime.name.clone()));
            }
            ui.weak("(built from its own relics)");
        });
    }
    if recipe.resources.is_empty() {
        ui.label(format!("{} credits", format::count(recipe.credits)));
        return clicked_prime;
    }
    let title = format!(
        "Resources ({}) · {} credits",
        recipe.resources.len(),
        format::count(recipe.credits)
    );
    let section = sections::expandable(ui, title, ("resources", id)).show(ui, |ui| {
        egui::Grid::new(("resource_table", id))
            .striped(true)
            // As tall as the icons, so every cell is centered beside them.
            .min_row_height(RESOURCE_ICON_SIZE)
            .num_columns(6)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                for h in [
                    "", // above the icons
                    "Resource",
                    "Planets",
                    "Suggested mission",
                    "Preferred mission",
                    "Enemy",
                ] {
                    ui.strong(h);
                }
                ui.end_row();
                let mut nav = None;
                for need in &recipe.resources {
                    nav = resource_row(ui, tasks, need, has_prefs).or(nav);
                    ui.end_row();
                }
                nav
            })
            .inner
    });
    clicked_prime.or(section.body_returned.flatten())
}

/// Returns the resource to open in the Wiki if its name was clicked.
fn resource_row(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    need: &ResourceNeed,
    has_prefs: bool,
) -> Option<Nav> {
    let icon = tasks.images.resource_icon_name(&need.name);
    images::show(ui, &tasks.images, icon.as_deref(), RESOURCE_ICON_SIZE);
    let name = format!("{} {}", format::count(need.count), need.name);
    let nav = ui
        .link(RichText::new(name).size(RELIC_NAME_TEXT_SIZE).strong())
        .on_hover_text("Open in Wiki: every place it drops")
        .clicked()
        .then(|| Nav::Resource(need.name.clone()));

    if need.planets.is_empty() {
        ui.weak("—").on_hover_text("Not a planet resource.");
    } else {
        ui.label(need.planets.join(", ")).on_hover_text(
            "Enemies and containers on these planets drop it. There's no data on how often, \
             so they aren't ranked.",
        );
    }

    let no_preferred = if has_prefs {
        "No Dark Sector or mission reward of your preferred mission types gives it."
    } else {
        "Set preferred mission types in Settings."
    };
    for (spot, missing) in [
        (
            &need.suggested,
            "No Dark Sector or mission reward gives it.",
        ),
        (&need.preferred, no_preferred),
    ] {
        match spot {
            Some(spot) => farming::resource_spot(ui, spot, &need.name),
            None => {
                ui.weak("—").on_hover_text(missing);
            }
        }
    }

    match &need.enemy {
        Some(e) => {
            ui.label(format!(
                "{} ({} per kill)",
                e.enemy,
                format::percent(e.chance)
            ));
        }
        None => {
            ui.weak("—")
                .on_hover_text("No enemy is listed as dropping it.");
        }
    }
    nav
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
    tasks: &Tasks,
    part: &PartPlan,
    refinement: Refinement,
    resurgence: Option<&Resurgence>,
) -> Option<Nav> {
    egui::Grid::new(("relic_table", &part.item))
        .striped(true)
        // As tall as the icons, so every cell is centered beside them.
        .min_row_height(RELIC_ICON_SIZE)
        // The icons have a column of their own (see `relic_row`).
        .num_columns(6)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            for h in [
                "", // above the icons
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
                nav = relic_row(ui, tasks, r, refinement, resurgence).or(nav);
                ui.end_row();
            }
            nav
        })
        .inner
}

fn relic_row(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    r: &RelicOption,
    refinement: Refinement,
    resurgence: Option<&Resurgence>,
) -> Option<Nav> {
    let resurgence = resurgence.filter(|res| res.has_relic(&r.relic));
    let gold = theme::resurgence(ui);
    let text = |s: String| {
        if r.vaulted {
            RichText::new(s).weak()
        } else {
            RichText::new(s)
        }
    };
    let name = RichText::new(&r.relic).size(RELIC_NAME_TEXT_SIZE);
    let name = if resurgence.is_some() {
        name.color(gold).strong()
    } else if r.vaulted {
        name.weak()
    } else {
        name.strong()
    };
    // The icon gets its own grid column, so the grid centers it and every text cell of
    // the row the same way.
    let icon = images::relic_icon_name(&r.relic, refinement);
    if r.vaulted && resurgence.is_none() {
        images::show_faded(ui, &tasks.images, icon.as_deref(), RELIC_ICON_SIZE);
    } else {
        images::show(ui, &tasks.images, icon.as_deref(), RELIC_ICON_SIZE);
    }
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
