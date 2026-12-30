//! The egui front end: an app shell with a collapsible sidebar, and one module per page.
//!
//! egui is immediate-mode: `ui` redraws everything every frame from `self`, so there are
//! no widget objects or listeners. Slow work runs in the background via [`tasks::Tasks`].

mod arsenal;
pub(crate) mod game_state;
mod history;
mod icons;
mod links;
mod nav;
mod relics;
mod screenshot;
mod search;
mod settings;
mod shared_lib;
mod tabs;
mod tasks;
mod update;
mod wiki;

use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use relicview_core::update::Updater;
use relicview_core::{DataInfo, Preferences, RefreshOutcome, RelicService, Resurgence};
use tokio::runtime::Handle;

use arsenal::primes::ListSettings;
use history::{History, Location};
use nav::{Nav, Page};
use settings::SettingsAction;
use shared_lib::{format, sections, theme};
use tasks::{Event, Tasks};
use update::{CheckTrigger, Updates};

/// What to show first (from command-line flags).
#[derive(Debug, Default)]
pub struct Launch {
    /// A Prime warframe or weapon to open, from `--warframe` or `--weapon`.
    pub prime: Option<String>,
    pub relic: Option<String>,
    pub resource: Option<String>,
}

/// State of the local drop-table copy.
#[derive(Default)]
pub struct DataState {
    pub info: Option<DataInfo>,
    pub refreshing: bool,
}

/// The preferences that change how farming plans and relic chances are calculated.
/// When any of these change, the open plan and relic are recalculated.
#[derive(Clone, PartialEq, Default)]
struct PlanInputs {
    mission_types: std::collections::BTreeSet<String>,
    chances: relicview_core::ChanceSettings,
}

impl PlanInputs {
    fn from_preferences(prefs: &Preferences) -> Self {
        Self {
            mission_types: prefs.mission_types.clone(),
            chances: prefs.chances,
        }
    }
}

pub struct RelicViewApp {
    tasks: Tasks,
    rx: Receiver<Event>,
    page: Page,
    data: DataState,
    prefs: Preferences,
    /// Preferences have been read from the database (don't save defaults over them).
    prefs_loaded: bool,
    /// Whether the check for new crafting recipes has finished.
    recipes_checked: bool,
    /// Plan inputs as last saved: plans are only recalculated when these change.
    saved_plan_inputs: PlanInputs,
    /// Recompute plans once the save in flight finishes.
    reload_after_save: bool,
    mission_types: Vec<String>,
    /// Latest problem worth showing in the status bar.
    error: Option<String>,
    arsenal: arsenal::ArsenalPage,
    relics: relics::RelicsPage,
    search: search::SearchPage,
    screenshot: Option<screenshot::ScreenshotJob>,
    resurgence: Option<Resurgence>,
    settings: settings::SettingsPage,
    game_state: game_state::GameStatePage,
    wiki: wiki::WikiPage,
    /// Where Back and Forward go.
    history: History,
    /// When Resurgence was last requested (re-checked after the rotation ends).
    resurgence_requested: Option<std::time::Instant>,
    /// New versions of RelicView.
    updates: Updates,
}

impl RelicViewApp {
    pub fn new(
        rt: Handle,
        ctx: egui::Context,
        service: RelicService,
        updater: Updater,
        launch: Launch,
    ) -> Self {
        let (tx, rx) = channel();
        let tasks = Tasks::new(rt, tx, ctx, service, updater);
        tasks.clean_up_update_files();

        // Show whatever is already in the database right away, then check for new data.
        tasks.run(|s| async move { Event::DataInfo(s.data_info().await) });
        tasks.run(|s| async move { Event::Preferences(s.preferences().await.map(Box::new)) });
        tasks.load_section_states();
        tasks.load_mission_types();
        tasks.load_arsenal_lists();
        tasks.load_relics();
        tasks.load_resources();
        tasks.images.load_item_images();
        tasks.load_resurgence();
        tasks.refresh(false);

        let screenshot = screenshot::ScreenshotJob::from_env();
        let screenshot_page = screenshot.as_ref().and_then(|s| s.page.as_deref());
        let page = match screenshot_page {
            Some("settings") => Page::Settings,
            Some("search") => Page::Search,
            Some("wiki" | "resources") => Page::Wiki,
            Some("relics") => Page::Relics,
            Some(p) if p.starts_with("gamestate") => Page::GameState,
            Some(_) => Page::Arsenal,
            None if launch.prime.is_some() => Page::Arsenal,
            None if launch.relic.is_some() => Page::Relics,
            None if launch.resource.is_some() => Page::Wiki,
            None => Page::Arsenal,
        };
        let mut wiki = wiki::WikiPage {
            resources: wiki::resources::ResourcesPage::with_pending(launch.resource),
            ..Default::default()
        };
        if screenshot_page == Some("resources") || (page == Page::Wiki && screenshot_page.is_none())
        {
            wiki.current_tab = wiki::WikiTab::Resources;
        }
        let mut arsenal = arsenal::ArsenalPage::new(launch.prime);
        arsenal.current_tab = match screenshot_page {
            Some("primary") => relicview_core::ArsenalKind::Primary,
            Some("secondary") => relicview_core::ArsenalKind::Secondary,
            Some("melee") => relicview_core::ArsenalKind::Melee,
            _ => relicview_core::ArsenalKind::Warframe,
        };
        let mut game_state = game_state::GameStatePage::with_tab(
            screenshot_page.and_then(game_state::GameStateTab::from_screenshot_page),
        );
        // Whichever page is open: it also tells whether Warframe has been patched.
        game_state.refresh_if_due(&tasks, jiff::Timestamp::now());
        Self {
            tasks,
            rx,
            page,
            screenshot,
            data: DataState {
                info: None,
                refreshing: true,
            },
            prefs: Preferences::default(),
            prefs_loaded: false,
            recipes_checked: false,
            saved_plan_inputs: PlanInputs::default(),
            reload_after_save: false,
            mission_types: Vec::new(),
            error: None,
            arsenal,
            relics: relics::RelicsPage::with_pending(launch.relic),
            search: Default::default(),
            resurgence: None,
            settings: Default::default(),
            game_state,
            wiki,
            history: History::default(),
            resurgence_requested: Some(std::time::Instant::now()),
            updates: Updates::default(),
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::DataInfo(r) => {
                    if let Some(info) = self.ok(r) {
                        self.data.info = info;
                    }
                }
                Event::RecipesRefreshed(r) => {
                    self.recipes_checked = true;
                    match r {
                        // The open plans and resource get the new recipes, and the
                        // Arsenal tabs their weapons and non-Primes (which Primes are
                        // weapons, and which non-Primes there are, come with the recipes).
                        Ok(true) => {
                            self.tasks.load_arsenal_lists();
                            self.arsenal.reload(&self.tasks);
                            self.tasks.load_resources();
                            self.wiki.resources.reload(&self.tasks);
                        }
                        Ok(false) => {}
                        // Plans work without recipes, so this isn't shown as an error.
                        Err(e) => tracing::warn!("couldn't download crafting recipes: {e:#}"),
                    }
                }
                Event::Refreshed(r) => {
                    self.data.refreshing = false;
                    // Recipes are matched to the drop data's items, so check them after it.
                    self.tasks.refresh_recipes();
                    if let Some(outcome) = self.ok(r) {
                        self.data.info = Some(outcome.info().clone());
                        if matches!(outcome, RefreshOutcome::Updated(_)) {
                            self.tasks.load_arsenal_lists();
                            self.tasks.load_relics();
                            self.tasks.load_mission_types();
                            self.arsenal.reload(&self.tasks);
                            self.relics.reload(&self.tasks);
                            self.tasks.load_resources();
                            self.wiki.resources.reload(&self.tasks);
                        }
                    }
                }
                Event::ArsenalLists(r) => {
                    if let Some(lists) = self.ok(r) {
                        self.arsenal.on_lists(lists, &self.tasks);
                    }
                }
                Event::Plan { prime, result } => self.arsenal.on_plan(prime, result),
                Event::Relics(r) => {
                    if let Some(list) = self.ok(r) {
                        self.relics.on_list(list, &self.tasks);
                    }
                }
                Event::Relic { relic, result } => self.relics.on_detail(relic, result),
                Event::Resources(r) => {
                    if let Some(list) = self.ok(r) {
                        self.wiki.resources.on_list(list, &self.tasks);
                    }
                }
                Event::Resource { resource, result } => {
                    self.wiki.resources.on_detail(resource, result)
                }
                Event::Preferences(r) => {
                    if let Some(p) = self.ok(r) {
                        self.arsenal.list_settings = ListSettings {
                            hide_vaulted: p.hide_vaulted_primes,
                            order: p.prime_list_order,
                            shows: p.arsenal_list_shows,
                        };
                        self.relics.hide_vaulted = p.hide_vaulted_relics;
                        self.relics.order = p.relic_list_order;
                        self.arsenal.set_last_opened(&p.last_opened);
                        self.saved_plan_inputs = PlanInputs::from_preferences(&p);
                        let first_load = !self.prefs_loaded;
                        // Screenshot runs drive the app by script: no surprise restarts.
                        if first_load && p.check_for_updates_at_startup && self.screenshot.is_none()
                        {
                            let trigger = CheckTrigger::Startup {
                                ask_first: p.ask_before_updating,
                            };
                            self.updates.check(&self.tasks, trigger);
                        }
                        self.prefs = *p;
                        self.prefs_loaded = true;
                        self.settings.on_preferences_loaded();
                    }
                }
                Event::SectionStates(r) => {
                    if let Some(states) = self.ok(r) {
                        sections::load(ctx, states);
                    }
                }
                Event::PreferencesSaved(r) => {
                    if self.ok(r).is_some() && std::mem::take(&mut self.reload_after_save) {
                        self.arsenal.reload(&self.tasks);
                        self.relics.reload(&self.tasks);
                        self.wiki.resources.reload(&self.tasks);
                    }
                }
                Event::MissionTypes(r) => {
                    if let Some(t) = self.ok(r) {
                        self.mission_types = t;
                    }
                }
                Event::Search(r) => self.search.on_result(r),
                Event::Resurgence(r) => {
                    // Keep the last known rotation if a check fails.
                    let r = self.ok(r).unwrap_or_else(|| self.resurgence.clone());
                    self.set_resurgence(r);
                }
                Event::UpdateChecked { trigger, result } => {
                    self.updates.on_checked(&self.tasks, trigger, result)
                }
                Event::WorldState(r) => {
                    self.game_state.on_loaded(r);
                    let outdated = self.game_state.patched_since_build();
                    self.arsenal.set_outdated(outdated);
                    self.wiki.resources.outdated = outdated;
                }
                Event::RewardBoards(r) => {
                    if let Some(boards) = self.ok(r) {
                        self.game_state.reward_boards = boards;
                    }
                }
                Event::UpdateInstalled(r) => self.updates.on_installed(ctx, r),
            }
        }
    }

    /// Unwrap a background result, recording the error for the status bar.
    fn ok<T>(&mut self, r: anyhow::Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!("{e:#}");
                self.error = Some(format!("{e:#}"));
                None
            }
        }
    }

    fn set_resurgence(&mut self, r: Option<Resurgence>) {
        self.resurgence = r.clone();
        self.arsenal.set_resurgence(r.clone());
        self.relics.set_resurgence(r);
    }

    /// When the current rotation ends, drop it and ask for the next one (at most every
    /// 10 minutes, in case the API hasn't caught up yet).
    fn check_resurgence_expiry(&mut self, ctx: &egui::Context) {
        let now = jiff::Timestamp::now();
        if let Some(r) = &self.resurgence {
            if now < r.expiry {
                let left =
                    std::time::Duration::try_from(r.expiry.duration_since(now)).unwrap_or_default();
                ctx.request_repaint_after(left.min(std::time::Duration::from_secs(3600)));
                return;
            }
            self.set_resurgence(None);
        }
        let due = self
            .resurgence_requested
            .is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(600));
        if due {
            self.resurgence_requested = Some(std::time::Instant::now());
            self.tasks.load_resurgence();
        }
    }

    fn navigate(&mut self, nav: Nav) {
        match nav {
            Nav::Prime(name) => {
                self.page = Page::Arsenal;
                self.arsenal.select(&name, &self.tasks);
            }
            Nav::Relic(r) => {
                self.page = Page::Relics;
                self.relics.select(&r, &self.tasks);
            }
            Nav::Resource(r) => {
                self.page = Page::Wiki;
                self.wiki.current_tab = wiki::WikiTab::Resources;
                self.wiki.resources.select(&r, &self.tasks);
            }
        }
    }

    /// Where the app is now, for Back and Forward.
    fn location(&self) -> Location {
        match self.page {
            Page::Arsenal => {
                let tab = self.arsenal.current_tab;
                Location::Arsenal {
                    tab,
                    selected: self.arsenal.selected(tab),
                }
            }
            Page::Relics => Location::Relics(self.relics.selected.clone()),
            Page::GameState => Location::GameState(self.game_state.current_tab),
            Page::Search => Location::Search,
            Page::Wiki => match self.wiki.current_tab {
                wiki::WikiTab::Rotations => Location::WikiRotations,
                wiki::WikiTab::Resources => {
                    Location::WikiResources(self.wiki.resources.selected.clone())
                }
            },
            Page::Settings => Location::Settings,
        }
    }

    /// Show a place from the history. A list place with nothing selected keeps the
    /// list's current selection.
    fn go_to(&mut self, location: Location) {
        match location {
            Location::Arsenal { tab, selected } => {
                self.page = Page::Arsenal;
                self.arsenal.current_tab = tab;
                if let Some(name) = selected {
                    self.arsenal.select(&name, &self.tasks);
                }
            }
            Location::Relics(selected) => {
                self.page = Page::Relics;
                if let Some(r) = selected {
                    self.relics.select(&r, &self.tasks);
                }
            }
            Location::GameState(tab) => {
                self.page = Page::GameState;
                self.game_state.current_tab = tab;
            }
            Location::Search => self.page = Page::Search,
            Location::WikiRotations => {
                self.page = Page::Wiki;
                self.wiki.current_tab = wiki::WikiTab::Rotations;
            }
            Location::WikiResources(selected) => {
                self.page = Page::Wiki;
                self.wiki.current_tab = wiki::WikiTab::Resources;
                if let Some(r) = selected {
                    self.wiki.resources.select(&r, &self.tasks);
                }
            }
            Location::Settings => self.page = Page::Settings,
        }
        self.history.arrived(self.location());
    }

    fn go_back(&mut self) {
        if let Some(place) = self.history.back() {
            self.go_to(place);
        }
    }

    fn go_forward(&mut self) {
        if let Some(place) = self.history.forward() {
            self.go_to(place);
        }
    }

    /// Back and Forward from the keyboard (Alt+← and Alt+→, or a keyboard's own Back and
    /// Forward keys) and the mouse's side buttons. While a text field has focus, Alt+←
    /// and Alt+→ are left to it.
    fn history_shortcuts(&mut self, ui: &egui::Ui) {
        use egui::{Key, Modifiers, PointerButton};
        let typing = ui.ctx().egui_wants_keyboard_input();
        let (back, forward) = ui.input_mut(|i| {
            let back = i.pointer.button_clicked(PointerButton::Extra1)
                || i.consume_key(Modifiers::NONE, Key::BrowserBack)
                || (!typing && i.consume_key(Modifiers::ALT, Key::ArrowLeft));
            let forward = i.pointer.button_clicked(PointerButton::Extra2)
                || i.consume_key(Modifiers::NONE, Key::BrowserForward)
                || (!typing && i.consume_key(Modifiers::ALT, Key::ArrowRight));
            (back, forward)
        });
        if back {
            self.go_back();
        }
        if forward {
            self.go_forward();
        }
    }

    /// Debug screenshots: everything the page needs has loaded.
    fn screenshot_ready(&self) -> bool {
        self.prefs_loaded
            && !self.data.refreshing
            && self.arsenal.is_settled()
            && self.relics.is_settled()
            && self.wiki.resources.is_settled()
            && self.relics.resurgence_checked()
            && self.tasks.images.is_idle()
            && self.game_state.is_settled()
            && self.recipes_checked
    }

    fn save_preferences(&mut self) {
        // Until the saved preferences arrive, `self.prefs` holds defaults: don't overwrite.
        if self.prefs_loaded {
            let plan_inputs = PlanInputs::from_preferences(&self.prefs);
            if plan_inputs != self.saved_plan_inputs {
                self.saved_plan_inputs = plan_inputs;
                self.reload_after_save = true;
            }
            self.tasks.save_preferences(self.prefs.clone());
        }
    }

    /// The lists own their "Hide vaulted" checkboxes and "Sort" and "Show" dropdowns, and the
    /// Arsenal tabs what's open on each; save them when they change.
    fn sync_page_preferences(&mut self) {
        let arsenal = self.arsenal.list_settings;
        let relics = &self.relics;
        let changed = arsenal.hide_vaulted != self.prefs.hide_vaulted_primes
            || relics.hide_vaulted != self.prefs.hide_vaulted_relics
            || arsenal.order != self.prefs.prime_list_order
            || arsenal.shows != self.prefs.arsenal_list_shows
            || relics.order != self.prefs.relic_list_order;
        if changed {
            self.prefs.hide_vaulted_primes = arsenal.hide_vaulted;
            self.prefs.hide_vaulted_relics = relics.hide_vaulted;
            self.prefs.prime_list_order = arsenal.order;
            self.prefs.arsenal_list_shows = arsenal.shows;
            self.prefs.relic_list_order = relics.order;
            self.save_preferences();
        }
        if let Some(last_opened) = self.arsenal.take_last_opened_change() {
            self.prefs.last_opened = last_opened;
            self.save_preferences();
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let expanded = !self.prefs.sidebar_collapsed;
        let t =
            ui.ctx()
                .animate_bool_with_time(egui::Id::unique("sidebar_expanded"), expanded, 0.15);
        let width = nav::COLLAPSED_WIDTH + (nav::EXPANDED_WIDTH - nav::COLLAPSED_WIDTH) * t;
        // No horizontal padding: the sidebar lays out its rows edge to edge so the icons
        // stay centered in the collapsed width.
        let frame = theme::bar_frame(ui, egui::Margin::symmetric(0, 4));
        let action = egui::Panel::left("nav")
            .resizable(false)
            .exact_size(width)
            .frame(frame)
            .show(ui, |ui| {
                let history = nav::HistoryButtons {
                    can_go_back: self.history.can_go_back(),
                    can_go_forward: self.history.can_go_forward(),
                };
                nav::sidebar(ui, self.page, t, history)
            })
            .inner;
        if action.toggle {
            self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
            self.save_preferences();
        }
        if let Some(page) = action.page {
            self.page = page;
        }
        if action.back {
            self.go_back();
        }
        if action.forward {
            self.go_forward();
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if self.data.refreshing {
                ui.spinner();
                ui.label("Checking for new drop data…");
            } else if let Some(info) = &self.data.info {
                ui.weak(format!("Drop data from {}", info.modified_date()));
            } else {
                ui.weak("No drop data yet");
            }
            if let Some(r) = &self.resurgence {
                ui.separator();
                let gold = theme::resurgence(ui);
                // The weapons would make the line too long; they're in its tooltip.
                let weapons = match r.weapons.len() {
                    0 => String::new(),
                    1 => " + 1 weapon".to_owned(),
                    n => format!(" + {n} weapons"),
                };
                let line = ui.label(
                    egui::RichText::new(format!(
                        "Prime Resurgence: {}{weapons} · until {}",
                        r.warframes.join(", "),
                        format::local_time(r.expiry)
                    ))
                    .color(gold),
                );
                if !r.weapons.is_empty() {
                    line.on_hover_text(format!("Weapons: {}", r.weapons.join(", ")));
                }
            }
            if let Some(e) = &self.error {
                ui.separator();
                ui.colored_label(ui.visuals().warn_fg_color, e);
                if ui.small_button("✕").on_hover_text("Dismiss").clicked() {
                    self.error = None;
                }
            }
        });
    }
}

impl eframe::App for RelicViewApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        let ready = self.screenshot_ready();
        if let Some(job) = &mut self.screenshot {
            job.raw_input(raw, ready);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_events(ui.ctx());
        theme::apply(ui.ctx(), &self.prefs);
        sections::apply(ui.ctx(), &self.prefs);
        self.check_resurgence_expiry(ui.ctx());
        let ready = self.screenshot_ready();
        if let Some(job) = &mut self.screenshot {
            job.tick(ui.ctx(), ready);
        }

        self.history_shortcuts(ui);
        self.sidebar(ui);
        let status_frame = theme::bar_frame(ui, egui::Margin::symmetric(10, 4));
        egui::Panel::bottom("status")
            .frame(status_frame)
            .show(ui, |ui| self.status_bar(ui));

        // Pages with relic chances show "Refinement" and "Players" dropdowns that edit
        // these preferences.
        let chances_before = self.prefs.chances;
        let chances = &mut self.prefs.chances;

        let mut nav = None;
        match self.page {
            Page::Arsenal => nav = self.arsenal.show(ui, &self.tasks, chances),
            Page::Relics => {
                let primes = &self.arsenal.kinds;
                nav = self.relics.show(ui, &self.tasks, primes, chances);
            }
            Page::GameState => {
                let resurgence = self.resurgence.as_ref();
                nav = self.game_state.show(ui, &self.tasks, resurgence);
            }
            Page::Search => {
                let players = &mut chances.squad_size;
                egui::CentralPanel::default()
                    .show(ui, |ui| self.search.show(ui, &self.tasks, players));
            }
            Page::Wiki => nav = self.wiki.show(ui, &self.tasks, &self.prefs.mission_types),
            Page::Settings => {
                let action = egui::CentralPanel::default()
                    .show(ui, |ui| {
                        self.settings.show(
                            ui,
                            &mut self.prefs,
                            &self.mission_types,
                            &self.data,
                            &self.updates,
                            &self.tasks.updater.install_kind,
                        )
                    })
                    .inner;
                match action {
                    SettingsAction::None => {}
                    SettingsAction::PreferencesChanged => self.save_preferences(),
                    SettingsAction::Refresh { force } => {
                        self.data.refreshing = true;
                        self.tasks.refresh(force);
                    }
                    SettingsAction::CheckForUpdate => {
                        self.updates.check(&self.tasks, CheckTrigger::Button)
                    }
                    SettingsAction::ResetSections => sections::reset_all(ui.ctx()),
                }
            }
        }
        if self.prefs.chances != chances_before {
            self.save_preferences();
        }
        self.sync_page_preferences();
        self.tasks
            .save_section_states(sections::take_writes(ui.ctx()));
        if let Some(nav) = nav {
            self.navigate(nav);
        }
        self.updates.dialog(ui, &self.tasks);
        // Remember where this frame ended up, for Back and Forward.
        self.history
            .observe(self.location(), self.prefs.history_size);
    }
}
