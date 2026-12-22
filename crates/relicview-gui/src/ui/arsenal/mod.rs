//! Arsenal page: Prime warframes and weapons, one sub-tab per kind along the top
//! (Warframes, Primary, Secondary, Melee). Every tab is the same page
//! ([`primes::PrimesPage`]) listing a different kind; this module picks the tab and
//! shares what the tabs have in common.

pub mod primes;

use std::collections::BTreeMap;

use eframe::egui;
use relicview_core::{ChanceSettings, PrimeKind, PrimePlan, PrimeSummary, Resurgence};

use super::nav::Nav;
use super::tabs::{self, Tab};
use super::tasks::Tasks;
use primes::{ListSettings, PrimesPage};

/// The sub-tabs, one per kind of Prime, in the order they're shown.
impl Tab for PrimeKind {
    const ALL: &'static [PrimeKind] = &PrimeKind::ALL;

    fn label(self) -> &'static str {
        match self {
            PrimeKind::Warframe => "Warframes",
            PrimeKind::Primary => "Primary",
            PrimeKind::Secondary => "Secondary",
            PrimeKind::Melee => "Melee",
        }
    }
}

pub struct ArsenalPage {
    /// The sub-tab currently shown.
    pub current_tab: PrimeKind,
    warframes: PrimesPage,
    primary: PrimesPage,
    secondary: PrimesPage,
    melee: PrimesPage,
    /// Every Prime's kind, for opening a Prime by name from anywhere.
    pub kinds: BTreeMap<String, PrimeKind>,
    /// "Hide vaulted" and "Sort", shared by every tab.
    pub list_settings: ListSettings,
    /// A Prime to open once the list has loaded (from `--warframe`, `--weapon` or a link).
    pending: Option<String>,
}

impl ArsenalPage {
    pub fn new(pending: Option<String>) -> Self {
        Self {
            current_tab: PrimeKind::Warframe,
            warframes: PrimesPage::new(PrimeKind::Warframe),
            primary: PrimesPage::new(PrimeKind::Primary),
            secondary: PrimesPage::new(PrimeKind::Secondary),
            melee: PrimesPage::new(PrimeKind::Melee),
            kinds: BTreeMap::new(),
            list_settings: ListSettings::default(),
            pending,
        }
    }

    fn page(&self, kind: PrimeKind) -> &PrimesPage {
        match kind {
            PrimeKind::Warframe => &self.warframes,
            PrimeKind::Primary => &self.primary,
            PrimeKind::Secondary => &self.secondary,
            PrimeKind::Melee => &self.melee,
        }
    }

    fn page_mut(&mut self, kind: PrimeKind) -> &mut PrimesPage {
        match kind {
            PrimeKind::Warframe => &mut self.warframes,
            PrimeKind::Primary => &mut self.primary,
            PrimeKind::Secondary => &mut self.secondary,
            PrimeKind::Melee => &mut self.melee,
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

    /// The Prime selected in a tab, if any.
    pub fn selected(&self, tab: PrimeKind) -> Option<String> {
        self.page(tab).selected.clone()
    }

    /// A new list of every Prime: each tab keeps its own kind.
    pub fn on_list(&mut self, list: Vec<PrimeSummary>, tasks: &Tasks) {
        self.kinds = list.iter().map(|p| (p.name.clone(), p.kind)).collect();
        for page in self.pages_mut() {
            page.on_list(&list);
        }
        if let Some(name) = self.pending.take() {
            let found = self.select(&name, tasks);
            // Weapons are only listed once the crafting recipes have downloaded, so a
            // weapon may still be on its way.
            let weapons_listed = list.iter().any(|p| p.kind != PrimeKind::Warframe);
            if !found && !weapons_listed {
                self.pending = Some(name);
            }
        }
    }

    pub fn on_plan(&mut self, prime: String, result: anyhow::Result<PrimePlan>) {
        let showing = self
            .pages_mut()
            .into_iter()
            .find(|p| p.selected.as_ref() == Some(&prime));
        if let Some(page) = showing {
            page.on_plan(prime, result);
        }
    }

    /// Open a Prime by name ("volt", "Braton Prime") in its tab. Waits for the list if it
    /// hasn't loaded yet. Returns whether the Prime was found (or is waited for).
    pub fn select(&mut self, name: &str, tasks: &Tasks) -> bool {
        if self.kinds.is_empty() {
            self.pending = Some(name.to_owned());
            return true;
        }
        for kind in PrimeKind::ALL {
            if let Some(found) = self.page(kind).find(name).map(str::to_owned) {
                self.current_tab = kind;
                self.page_mut(kind).select(&found, tasks);
                return true;
            }
        }
        let current = self.current_tab;
        self.page_mut(current).error = Some(format!("no Prime named `{name}`"));
        false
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

    /// Nothing loading or waiting to be opened (used by the debug screenshot).
    pub fn is_settled(&self) -> bool {
        let pages_settled = PrimeKind::ALL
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
        let mut settings = self.list_settings;
        let current = self.current_tab;
        let nav = self
            .page_mut(current)
            .show(ui, tasks, chances, &mut settings);
        self.list_settings = settings;
        nav
    }
}
