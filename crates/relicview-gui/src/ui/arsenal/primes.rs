//! One Arsenal tab (Warframes, Primary, Secondary or Melee): pick a warframe or weapon,
//! see where to get each part (the relics for a Prime, the drop tables' other rewards
//! for a non-Prime) and what building it takes.
//!
//! The list has three groups: the Primes, the non-Primes whose parts are in the drop
//! tables, and the rest, whose sources the drop tables don't cover.

use eframe::egui::{self, RichText};
use relicview_core::{
    ArsenalKind, ArsenalPlan, ArsenalShows, ChanceSettings, FarmOption, ListOrder, NonPrimeSummary,
    PartDrop, PartPlan, PartRecipe, PrimeSummary, Refinement, RelicOption, ResourceNeed,
    Resurgence,
};

use crate::ui::chance_picker;
use crate::ui::farming;
use crate::ui::format;
use crate::ui::images;
use crate::ui::list_order::{self, SourceGroup};
use crate::ui::nav::Nav;
use crate::ui::sections;
use crate::ui::tasks::{ArsenalLists, Tasks};
use crate::ui::theme::{self, ColorRole};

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
fn prime_legends_note(kind: ArsenalKind) -> &'static str {
    match kind {
        ArsenalKind::Warframe => {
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
    /// The "Show" dropdown: Primes, non-Primes or both.
    pub shows: ArsenalShows,
}

/// Explains the list's last group, and a page of one of its items.
const NO_DROP_DATA_NOTE: &str = "None of its parts are in the drop tables. It comes from \
     somewhere they don't cover: the Market, a quest, the Clan Dojo, a syndicate or another \
     vendor, for example.";

/// Where the Market prices come from, shown when hovering one.
const MARKET_PRICE_SOURCE: &str = "From warframestat.us item data (WFCD's warframe-items), \
     which takes it from the Warframe Wiki (CC BY-NC-SA 3.0).";

pub struct PrimesPage {
    /// The kind of warframe or weapon this tab lists.
    pub kind: ArsenalKind,
    /// The Primes of this kind.
    list: Vec<PrimeSummary>,
    /// The non-Primes of this kind.
    non_primes: Vec<NonPrimeSummary>,
    filter: String,
    pub selected: Option<String>,
    plan: Option<ArsenalPlan>,
    loading: bool,
    pub error: Option<String>,
    /// Current Prime Resurgence: its Primes are shown in gold.
    pub resurgence: Option<Resurgence>,
}

impl PrimesPage {
    pub fn new(kind: ArsenalKind) -> Self {
        Self {
            kind,
            list: Vec::new(),
            non_primes: Vec::new(),
            filter: String::new(),
            selected: None,
            plan: None,
            loading: false,
            error: None,
            resurgence: None,
        }
    }

    /// The warframes or weapons of this tab's kind, from lists of all of them.
    pub fn on_lists(&mut self, lists: &ArsenalLists) {
        self.list = lists
            .primes
            .iter()
            .filter(|p| p.kind == self.kind)
            .cloned()
            .collect();
        self.non_primes = lists
            .non_primes
            .iter()
            .filter(|n| n.kind == self.kind)
            .cloned()
            .collect();
        let still_listed = |name: &String| self.is_listed(name);
        if self.selected.as_ref().is_some_and(|s| !still_listed(s)) {
            self.selected = None;
            self.plan = None;
        }
    }

    /// The Primes the list shows, in its order: matching `filter` (lowercase) and the
    /// "Hide vaulted" and "Sort" `settings`.
    fn visible_primes(&self, settings: &ListSettings, filter: &str) -> Vec<&PrimeSummary> {
        let mut visible: Vec<&PrimeSummary> = self
            .list
            .iter()
            .filter(|w| {
                let hidden = settings.hide_vaulted && self.source_group(w) == SourceGroup::Vaulted;
                !hidden && w.name.to_lowercase().contains(filter)
            })
            .collect();
        visible.sort_by_cached_key(|w| {
            list_order::sort_key(settings.order, &w.name, self.source_group(w))
        });
        visible
    }

    /// The first item the list shows (with no filter), to open when nothing has been
    /// opened on this tab before.
    pub fn first_listed(&self, settings: &ListSettings) -> Option<String> {
        if settings.shows.primes()
            && let Some(first) = self.visible_primes(settings, "").first()
        {
            return Some(first.name.clone());
        }
        if !settings.shows.non_primes() {
            return None;
        }
        // The non-Primes are listed with drop data first.
        let with_drops = self.non_primes.iter().find(|n| n.has_drops);
        with_drops
            .or_else(|| self.non_primes.first())
            .map(|n| n.name.clone())
    }

    /// Whether this tab has its lists yet.
    pub fn has_list(&self) -> bool {
        !self.list.is_empty() || !self.non_primes.is_empty()
    }

    /// Every name this tab lists, Primes first.
    fn names(&self) -> impl Iterator<Item = &str> {
        let primes = self.list.iter().map(|p| p.name.as_str());
        primes.chain(self.non_primes.iter().map(|n| n.name.as_str()))
    }

    pub fn is_listed(&self, name: &str) -> bool {
        self.names().any(|listed| listed == name)
    }

    /// Whether `name` is listed and the "Show" setting shows it.
    pub fn is_shown(&self, name: &str, settings: &ListSettings) -> bool {
        let prime = self.list.iter().any(|p| p.name == name);
        let non_prime = self.non_prime(name).is_some();
        (prime && settings.shows.primes()) || (non_prime && settings.shows.non_primes())
    }

    fn non_prime(&self, name: &str) -> Option<&NonPrimeSummary> {
        self.non_primes.iter().find(|n| n.name == name)
    }

    /// The name as listed if this tab lists `name`, ignoring case. A name nothing is
    /// called exactly can leave out " Prime": "volt" is Volt, "volt prime" Volt Prime.
    pub fn find(&self, name: &str) -> Option<&str> {
        let wanted = name.trim().to_lowercase();
        let exact = self.names().find(|listed| listed.to_lowercase() == wanted);
        let with_prime = format!("{wanted} prime");
        exact.or_else(|| {
            self.list
                .iter()
                .map(|p| p.name.as_str())
                .find(|listed| listed.to_lowercase() == with_prime)
        })
    }

    pub fn on_plan(&mut self, prime: String, result: anyhow::Result<ArsenalPlan>) {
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

    /// Select a warframe or weapon this tab lists, by its name as listed (see
    /// [`Self::find`]).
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
        // "Hide vaulted" and "Sort" are about the Primes.
        let primes_shown = settings.shows.primes();
        ui.add_enabled(
            primes_shown,
            egui::Checkbox::new(&mut settings.hide_vaulted, "Hide vaulted"),
        )
        .on_hover_text(
            "Hide Primes with at least one part that no current mission drops a relic for",
        );
        list_order::dropdown_grid(ui, "arsenal", |ui| {
            show_row(ui, &mut settings.shows);
            list_order::sort_row(ui, plural, &mut settings.order, primes_shown);
        });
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
                let primes = if settings.shows.primes() {
                    self.visible_primes(settings, &filter)
                } else {
                    Vec::new()
                };
                if !primes.is_empty() {
                    list_heading(ui, "Prime", "Primes: their parts come from relics");
                }
                for w in primes {
                    let selected = self.selected.as_ref() == Some(&w.name);
                    let group = self.source_group(w);
                    let text = group.list_name(ui, &w.name, selected);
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
                let groups = [
                    (
                        true,
                        "Non-Prime",
                        "Not Primes: their parts are in the drop tables (mission rewards, \
                         bounties, enemies and more)",
                    ),
                    (false, "No drop data yet", NO_DROP_DATA_NOTE),
                ];
                let groups = if settings.shows.non_primes() {
                    &groups[..]
                } else {
                    &[]
                };
                for &(has_drops, heading, note) in groups {
                    let mut group = self
                        .non_primes
                        .iter()
                        .filter(|n| n.has_drops == has_drops)
                        .filter(|n| n.name.to_lowercase().contains(&filter))
                        .peekable();
                    if group.peek().is_none() {
                        continue;
                    }
                    list_heading(ui, heading, note);
                    for n in group {
                        let selected = self.selected.as_ref() == Some(&n.name);
                        let text = RichText::new(&n.name);
                        let text = if selected { text.strong() } else { text };
                        if ui.selectable_label(selected, text).clicked() && !selected {
                            clicked = Some(n.name.clone());
                        }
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
                }
                if plan.parts.is_empty() {
                    theme::card(ui, |ui| {
                        ui.label(card_heading(ui, "No parts"));
                        ui.label(format!(
                            "DE's game data has no recipe for {}, so there are no parts to \
                             farm: it's bought or earned whole (from the Market, a quest or a \
                             vendor, for example).",
                            plan.name
                        ));
                    });
                }
                for part in &plan.parts {
                    let shown = if plan.from_relics {
                        show_part(ui, tasks, plan, part, self.resurgence.as_ref())
                    } else {
                        show_dropped_part(ui, tasks, plan, part)
                    };
                    nav = shown.or(nav.take());
                }
            });
        nav
    }

    /// Everything next to the portrait: name, dropdowns, notes and the Resurgence banner.
    fn show_header(
        &self,
        ui: &mut egui::Ui,
        name: &str,
        plan: Option<&ArsenalPlan>,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        let group = self
            .list
            .iter()
            .find(|w| w.name == name)
            .map_or(SourceGroup::Standard, |w| self.source_group(w));
        let non_prime = self.non_prime(name);
        ui.horizontal(|ui| {
            let title = group
                .styled_name(ui, name)
                .size(theme::PAGE_TITLE_SIZE)
                .strong();
            let title = match group.highlight() {
                Some(_) => title,
                None if group == SourceGroup::Vaulted => title,
                None => title.color(theme::color(ui, ColorRole::Heading)),
            };
            ui.label(title);
            if group == SourceGroup::Vaulted {
                theme::badge(ui, "Vaulted", theme::color(ui, ColorRole::Bad));
            }
            if non_prime.is_some_and(|n| !n.has_drops) {
                theme::badge(ui, "No drop data yet", theme::color(ui, ColorRole::Warning));
            }
            if self.loading {
                ui.spinner();
            }
            // Relic chances only matter for a Prime.
            if non_prime.is_none() {
                chance_picker::show_at_right(ui, plural(self.kind), chances);
            }
        });
        if non_prime.is_some_and(|n| !n.has_drops) {
            ui.label(RichText::new(NO_DROP_DATA_NOTE).color(theme::color(ui, ColorRole::Warning)));
        }
        if let Some(price) = plan.and_then(|p| p.market_price) {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label("Sold at the Market for");
                ui.label(
                    RichText::new(price.describe()).color(theme::color(ui, ColorRole::Credits)),
                );
            })
            .response
            .on_hover_text(MARKET_PRICE_SOURCE);
        }
        if group == SourceGroup::PrimeLegends {
            let note = prime_legends_note(self.kind);
            ui.label(RichText::new(note).color(theme::prime_legends(ui)));
        }
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        let nav = self.resurgence_banner(ui, name);
        // Preferred mission types only matter if something can be farmed.
        let farmable = |plan: &&ArsenalPlan| {
            plan.from_relics || plan.parts.iter().any(|p| !p.drops.is_empty())
        };
        if let Some(plan) = plan.filter(farmable) {
            if plan.preferred_types.is_empty() {
                ui.weak("No preferred mission types set: choose some in Settings to get a preferred mission.");
            } else {
                ui.weak(format!(
                    "Preferred mission types: {}",
                    plan.preferred_types.join(", ")
                ));
            }
            if plan.from_relics {
                ui.weak(chance_picker::chances_note(&plan.chances));
            }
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
            if vaulted && self.kind == ArsenalKind::Warframe {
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
        theme::card_frame(ui)
            .stroke(egui::Stroke::new(1.5, gold))
            .fill(theme::color(ui, ColorRole::Card).lerp_to_gamma(gold, 0.06))
            .inner_margin(egui::Margin::same(8))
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

/// "warframes", "primary weapons", ...
fn plural(kind: ArsenalKind) -> &'static str {
    match kind {
        ArsenalKind::Warframe => "warframes",
        ArsenalKind::Primary => "primary weapons",
        ArsenalKind::Secondary => "secondary weapons",
        ArsenalKind::Melee => "melee weapons",
    }
}

/// Shown while a tab's list is empty.
fn empty_list_note(kind: ArsenalKind) -> &'static str {
    match kind {
        ArsenalKind::Warframe => "No warframes yet. Drop data is downloading…",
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
    plan: &ArsenalPlan,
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
    theme::card(ui, |ui| {
        part_heading(ui, tasks, plan, part);
        egui::Grid::new(("best", &part.item))
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Ideal")
                        .strong()
                        .color(theme::color(ui, ColorRole::Good)),
                )
                .on_hover_text("The best place to farm this part, whatever the mission type");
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
                ui.label(
                    RichText::new("Preferred")
                        .strong()
                        .color(theme::color(ui, ColorRole::Link)),
                )
                .on_hover_text("The best place among your preferred mission types");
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
}

/// The "Show" dropdown (which warframes or weapons the list shows), as one row of a
/// [`list_order::dropdown_grid`].
fn show_row(ui: &mut egui::Ui, shows: &mut ArsenalShows) {
    ui.label("Show");
    egui::ComboBox::from_id_salt("arsenal_shows")
        .selected_text(shows.label())
        .show_ui(ui, |ui| {
            for choice in ArsenalShows::ALL {
                ui.selectable_value(shows, choice, choice.label());
            }
        });
    ui.end_row();
}

/// A heading in the list, above the Primes or a group of non-Primes. `note` explains
/// the group.
fn list_heading(ui: &mut egui::Ui, heading: &str, note: &str) {
    ui.add_space(10.0);
    let text = RichText::new(heading)
        .strong()
        .color(theme::color(ui, ColorRole::Heading));
    ui.label(text).on_hover_text(note);
    ui.separator();
}

/// A card's heading, as big as a part's.
fn card_heading(ui: &egui::Ui, text: &str) -> RichText {
    RichText::new(text)
        .size(PART_HEADING_TEXT_SIZE)
        .color(theme::color(ui, ColorRole::Heading))
}

/// A part card's first line: its icon, its name and how many it takes.
fn part_heading(ui: &mut egui::Ui, tasks: &Tasks, plan: &ArsenalPlan, part: &PartPlan) {
    ui.horizontal(|ui| {
        let icon = tasks.images.part_icon_name(&plan.name, &part.part);
        images::show(ui, &tasks.images, icon.as_deref(), PART_ICON_SIZE);
        ui.label(card_heading(ui, &part.part));
        if part.needed > 1 {
            let count = RichText::new(format!("×{}", part.needed)).size(PART_HEADING_TEXT_SIZE);
            ui.label(count).on_hover_text(format!(
                "{} takes {} of these, so it's farmed {} times.",
                plan.name, part.needed, part.needed
            ));
        }
    });
}

/// One part of a non-Prime's plan: the most likely place to get it, the most likely
/// among the preferred mission types, and every place it drops.
fn show_dropped_part(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    plan: &ArsenalPlan,
    part: &PartPlan,
) -> Option<Nav> {
    let has_prefs = !plan.preferred_types.is_empty();
    theme::card(ui, |ui| {
        part_heading(ui, tasks, plan, part);
        if part.drops.is_empty() {
            let note = if part.part == "Blueprint" {
                "Not in the drop tables. A blueprint like this usually comes from the Market, \
                 the Clan Dojo or a vendor."
            } else {
                "Not in the drop tables: it comes from somewhere they don't cover."
            };
            ui.weak(note);
        } else {
            egui::Grid::new(("best_drop", &part.item))
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Ideal")
                            .strong()
                            .color(theme::color(ui, ColorRole::Good)),
                    )
                    .on_hover_text("The place most likely to give this part");
                    drop_line(ui, part.best_drop.as_ref(), "");
                    ui.end_row();
                    ui.label(
                        RichText::new("Preferred")
                            .strong()
                            .color(theme::color(ui, ColorRole::Link)),
                    )
                    .on_hover_text("The most likely mission of your preferred mission types");
                    let missing = if has_prefs {
                        "No mission of your preferred mission types gives it."
                    } else {
                        "Set preferred mission types in Settings."
                    };
                    drop_line(ui, part.preferred_drop.as_ref(), missing);
                    ui.end_row();
                });
            ui.add_space(4.0);
            let title = format!("Where it drops ({})", part.drops.len());
            sections::expandable(ui, title, ("drops", &part.item)).show(ui, |ui| {
                drop_table(ui, plan, part);
            });
        }
        let recipe = part.recipe.as_ref()?;
        show_recipe(ui, tasks, &part.item, recipe, has_prefs)
    })
}

/// A place that gives a part, and how likely it is, on one line.
fn drop_line(ui: &mut egui::Ui, drop: Option<&PartDrop>, missing: &str) {
    let Some(drop) = drop else {
        ui.weak(missing);
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(format::drop_source(&drop.source));
        ui.label(
            RichText::new(format::drop_chance(drop))
                .strong()
                .color(theme::color(ui, ColorRole::Chance)),
        );
    });
}

/// Every place that gives a part, most likely first. Missions of the preferred types
/// are in the preferred color.
fn drop_table(ui: &mut egui::Ui, plan: &ArsenalPlan, part: &PartPlan) {
    let preferred = |drop: &PartDrop| {
        drop.source
            .game_mode()
            .is_some_and(|mode| plan.preferred_types.iter().any(|p| p == mode))
    };
    egui::Grid::new(("drop_table", &part.item))
        .striped(true)
        .num_columns(3)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            for h in ["Where", "Kind", "Chance"] {
                ui.strong(h);
            }
            ui.end_row();
            for drop in &part.drops {
                let place = RichText::new(format::drop_source(&drop.source));
                let place = if preferred(drop) {
                    place.strong().color(theme::color(ui, ColorRole::Link))
                } else {
                    place
                };
                let response = ui.label(place);
                if let Some(mode) = drop.source.game_mode() {
                    response.on_hover_text(format::rotation_hint(mode, drop.source.rotation()));
                }
                ui.weak(format::drop_source_kind(&drop.source));
                ui.label(
                    RichText::new(format::drop_chance(drop))
                        .color(theme::color(ui, ColorRole::Chance)),
                );
                ui.end_row();
            }
        });
}

/// The box above the parts: what the whole Prime takes to build, every part's
/// resources and credits added up, with where to farm each resource. Returns the
/// resource to open in the Wiki if one was clicked.
fn show_total(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    plan: &ArsenalPlan,
    total: &PartRecipe,
) -> Option<Nav> {
    let has_prefs = !plan.preferred_types.is_empty();
    theme::card(ui, |ui| {
        let heading = RichText::new("All parts")
            .size(PART_HEADING_TEXT_SIZE)
            .color(theme::color(ui, ColorRole::Heading));
        ui.label(heading);
        ui.weak(format!(
            "Everything the whole {} takes to build: every part's resources and credits added up.",
            plan.kind.description()
        ));
        let id = format!("{} all parts", plan.name);
        show_recipe(ui, tasks, &id, total, has_prefs)
    })
}

/// What a recipe takes to build: other warframes or weapons it's built from, and resources with where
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
    for item in &recipe.other_items {
        ui.horizontal(|ui| {
            ui.label(format!("Also takes {} ×", item.count));
            let link = ui.link(RichText::new(&item.name).strong());
            if link.on_hover_text("Open in Arsenal").clicked() {
                clicked_prime = Some(Nav::Prime(item.name.clone()));
            }
            if item.from_relics {
                ui.weak("(built from its own relics)");
            } else {
                ui.weak("(built from its own blueprint)");
            }
        });
    }
    if recipe.resources.is_empty() {
        ui.label(
            RichText::new(format!("{} credits", format::count(recipe.credits)))
                .color(theme::color(ui, ColorRole::Credits)),
        );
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
            let line = ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(format::mission(&f.mission));
                ui.weak("—");
                let relic_color = theme::tier(ui, &f.relic).unwrap_or(ui.visuals().text_color());
                ui.label(RichText::new(&f.relic).strong().color(relic_color));
                ui.label(
                    RichText::new(format!("{} per reward", format::percent(f.part_chance)))
                        .color(theme::color(ui, ColorRole::Chance)),
                );
            });
            line.response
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
        match theme::tier(ui, &r.relic) {
            Some(color) => name.color(color).strong(),
            None => name.strong(),
        }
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
    match theme::rarity(ui, &r.rarity).filter(|_| !r.vaulted) {
        Some(color) => ui.label(RichText::new(&r.rarity).color(color)),
        None => ui.label(text(r.rarity.clone())),
    };
    if r.vaulted {
        ui.label(text(format::percent(r.chance)));
    } else {
        ui.label(
            RichText::new(format::percent(r.chance))
                .strong()
                .color(theme::color(ui, ColorRole::Chance)),
        );
    }
    if let Some(res) = resurgence.filter(|_| r.vaulted) {
        theme::badge(ui, "Prime Resurgence", gold).on_hover_text(format!(
            "Vaulted, but sold by Varzia until {}",
            format::local_time(res.expiry)
        ));
        ui.weak("—");
        return nav;
    }
    if r.vaulted {
        theme::badge(ui, "Vaulted", theme::color(ui, ColorRole::Bad))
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
