//! Arsenal page: warframes and weapons, one sub-tab per kind along the top (Warframes,
//! Primary, Secondary, Melee). Every tab is the same page ([`primes::PrimesPage`])
//! listing a different kind: the Primes first, then the non-Primes. This module picks
//! the tab and shares what the tabs have in common.

pub mod primes;

use std::collections::BTreeMap;

use eframe::egui;
use relicview_core::{ArsenalKind, ArsenalPlan, ChanceSettings, LastOpened, Resurgence};

use super::nav::Nav;
use super::tabs::{self, Tab};
use super::tasks::{ArsenalLists, Tasks};
use primes::{ListSettings, PrimesPage};

/// The sub-tabs, one per kind of warframe or weapon, in the order they're shown.
impl Tab for ArsenalKind {
    const ALL: &'static [ArsenalKind] = &ArsenalKind::ALL;

    fn label(self) -> &'static str {
        match self {
            ArsenalKind::Warframe => "Warframes",
            ArsenalKind::Primary => "Primary",
            ArsenalKind::Secondary => "Secondary",
            ArsenalKind::Melee => "Melee",
        }
    }
}

pub struct ArsenalPage {
    /// The sub-tab currently shown.
    pub current_tab: ArsenalKind,
    warframes: PrimesPage,
    primary: PrimesPage,
    secondary: PrimesPage,
    melee: PrimesPage,
    /// Every listed warframe's and weapon's kind, for opening one by name from anywhere.
    pub kinds: BTreeMap<String, ArsenalKind>,
    /// "Hide vaulted" and "Sort", shared by every tab.
    pub list_settings: ListSettings,
    /// A warframe or weapon to open once the lists have loaded (from `--warframe`,
    /// `--weapon` or a link).
    pending: Option<String>,
    /// The item last open on each tab, from the preferences: a tab shown with nothing
    /// selected opens on it. `None` until the preferences have loaded.
    last_opened: Option<LastOpened>,
    /// The lists include the weapons and non-Primes, which come with the recipes.
    recipes_listed: bool,
}

impl ArsenalPage {
    pub fn new(pending: Option<String>) -> Self {
        Self {
            current_tab: ArsenalKind::Warframe,
            warframes: PrimesPage::new(ArsenalKind::Warframe),
            primary: PrimesPage::new(ArsenalKind::Primary),
            secondary: PrimesPage::new(ArsenalKind::Secondary),
            melee: PrimesPage::new(ArsenalKind::Melee),
            kinds: BTreeMap::new(),
            list_settings: ListSettings::default(),
            pending,
            last_opened: None,
            recipes_listed: false,
        }
    }

    fn page(&self, kind: ArsenalKind) -> &PrimesPage {
        match kind {
            ArsenalKind::Warframe => &self.warframes,
            ArsenalKind::Primary => &self.primary,
            ArsenalKind::Secondary => &self.secondary,
            ArsenalKind::Melee => &self.melee,
        }
    }

    fn page_mut(&mut self, kind: ArsenalKind) -> &mut PrimesPage {
        match kind {
            ArsenalKind::Warframe => &mut self.warframes,
            ArsenalKind::Primary => &mut self.primary,
            ArsenalKind::Secondary => &mut self.secondary,
            ArsenalKind::Melee => &mut self.melee,
        }
    }

    fn pages_mut(&mut self) -> [&mut PrimesPage; 4] {
        [
            &mut self.warframes,
            &mut self.primary,
            &mut self.secondary,
            &mut self.melee,
        ]
    }

    /// The warframe or weapon selected in a tab, if any.
    pub fn selected(&self, tab: ArsenalKind) -> Option<String> {
        self.page(tab).selected.clone()
    }

    /// New lists of every warframe and weapon: each tab keeps its own kind.
    pub fn on_lists(&mut self, lists: ArsenalLists, tasks: &Tasks) {
        let primes = lists.primes.iter().map(|p| (p.name.clone(), p.kind));
        let non_primes = lists.non_primes.iter().map(|n| (n.name.clone(), n.kind));
        self.kinds = primes.chain(non_primes).collect();
        for page in self.pages_mut() {
            page.on_lists(&lists);
        }
        self.recipes_listed = !lists.non_primes.is_empty();
        if let Some(name) = self.pending.take() {
            let found = self.select(&name, tasks);
            // Weapons and non-Primes are only listed once the crafting recipes have
            // downloaded, so one may still be on its way.
            if !found && !self.recipes_listed {
                self.pending = Some(name);
            }
        }
    }

    pub fn on_plan(&mut self, prime: String, result: anyhow::Result<ArsenalPlan>) {
        let showing = self
            .pages_mut()
            .into_iter()
            .find(|p| p.selected.as_ref() == Some(&prime));
        if let Some(page) = showing {
            page.on_plan(prime, result);
        }
    }

    /// Open a warframe or weapon by name ("Volt", "braton prime", "kullervo") in its tab
    /// (see [`PrimesPage::find`]). Waits for the lists if they haven't loaded yet.
    /// Returns whether it was found (or is waited for).
    pub fn select(&mut self, name: &str, tasks: &Tasks) -> bool {
        if self.kinds.is_empty() {
            self.pending = Some(name.to_owned());
            return true;
        }
        for kind in ArsenalKind::ALL {
            if let Some(found) = self.page(kind).find(name).map(str::to_owned) {
                self.current_tab = kind;
                self.page_mut(kind).select(&found, tasks);
                return true;
            }
        }
        let current = self.current_tab;
        self.page_mut(current).error = Some(format!("nothing named `{name}`"));
        false
    }

    /// The items last open on each tab, from the saved preferences. Only the first time:
    /// after that, the tabs themselves are what's last open.
    pub fn set_last_opened(&mut self, saved: &LastOpened) {
        if self.last_opened.is_none() {
            self.last_opened = Some(saved.clone());
        }
    }

    /// If a tab's selection changed since the last call, the items now last open on each
    /// tab, to save.
    pub fn take_last_opened_change(&mut self) -> Option<LastOpened> {
        let mut last = self.last_opened.clone()?;
        let mut changed = false;
        for kind in ArsenalKind::ALL {
            if let Some(selected) = &self.page(kind).selected
                && last.get(kind) != Some(selected.as_str())
            {
                last.set(kind, selected);
                changed = true;
            }
        }
        if !changed {
            return None;
        }
        self.last_opened = Some(last.clone());
        Some(last)
    }

    /// A tab shown with nothing selected opens on the item last open on it, or on the
    /// first item of its list if there's none (or it's no longer listed, or the "Show"
    /// setting hides it).
    fn open_remembered(&mut self, kind: ArsenalKind, tasks: &Tasks) {
        let page = self.page(kind);
        if self.pending.is_some() || page.selected.is_some() || !page.has_list() {
            return;
        }
        let Some(last) = &self.last_opened else {
            return;
        };
        let remembered = last.get(kind);
        if remembered.is_some_and(|name| !page.is_listed(name)) && !self.recipes_listed {
            // It may be a weapon or non-Prime, which come with the recipes: wait for them.
            return;
        }
        let name = remembered
            .filter(|name| page.is_shown(name, &self.list_settings))
            .map(str::to_owned)
            .or_else(|| page.first_listed(&self.list_settings));
        if let Some(name) = name {
            self.page_mut(kind).select(&name, tasks);
        }
    }

    /// Recompute the open plans, e.g. after preferences or data changed.
    pub fn reload(&mut self, tasks: &Tasks) {
        for page in self.pages_mut() {
            page.reload(tasks);
        }
    }

    pub fn set_resurgence(&mut self, resurgence: Option<Resurgence>) {
        for page in self.pages_mut() {
            page.resurgence = resurgence.clone();
        }
    }

    /// Whether Warframe has been patched since this version of RelicView was built.
    pub fn set_outdated(&mut self, outdated: bool) {
        for page in self.pages_mut() {
            page.outdated = outdated;
        }
    }

    /// Nothing loading or waiting to be opened (used by the debug screenshot).
    pub fn is_settled(&self) -> bool {
        let pages_settled = ArsenalKind::ALL
            .iter()
            .all(|kind| self.page(*kind).is_settled());
        self.pending.is_none() && pages_settled
    }

    /// Draw the sub-tab bar and the current sub-tab. Returns a link the user clicked, if
    /// it points to another page. `chances` are the chance-settings preferences.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        tabs::tab_bar(ui, "arsenal_tabs", &mut self.current_tab);
        let current = self.current_tab;
        self.open_remembered(current, tasks);
        let mut settings = self.list_settings;
        let nav = self
            .page_mut(current)
            .show(ui, tasks, chances, &mut settings);
        self.list_settings = settings;
        nav
    }
}
