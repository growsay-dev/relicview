//! The egui front end: an app shell with a collapsible sidebar, and one module per page.
//!
//! egui is immediate-mode: `ui` redraws everything every frame from `self`, so there are
//! no widget objects or listeners. Slow work runs in the background via [`tasks::Tasks`].

mod arsenal;
mod chance_picker;
mod format;
mod icons;
mod list_order;
mod nav;
mod relics;
mod screenshot;
mod search;
mod settings;
mod tasks;
mod theme;
mod wiki;

use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use relicview_core::{DataInfo, Preferences, RefreshOutcome, RelicService, Resurgence};
use tokio::runtime::Handle;

use nav::{Nav, Page};
use settings::SettingsAction;
use tasks::{Event, Tasks};

/// What to show first (from command-line flags).
#[derive(Debug, Default)]
pub struct Launch {
    pub warframe: Option<String>,
    pub relic: Option<String>,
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
    wiki: wiki::WikiPage,
    /// When Resurgence was last requested (re-checked after the rotation ends).
    resurgence_requested: Option<std::time::Instant>,
}

impl RelicViewApp {
    pub fn new(rt: Handle, ctx: egui::Context, service: RelicService, launch: Launch) -> Self {
        let (tx, rx) = channel();
        let tasks = Tasks::new(rt, tx, ctx, service);

        // Show whatever is already in the database right away, then check for new data.
        tasks.run(|s| async move { Event::DataInfo(s.data_info().await) });
        tasks.run(|s| async move { Event::Preferences(s.preferences().await) });
        tasks.load_mission_types();
        tasks.load_warframes();
        tasks.load_relics();
        tasks.load_resurgence();
        tasks.refresh(false);

        let screenshot = screenshot::ScreenshotJob::from_env();
        let page = match screenshot.as_ref().and_then(|s| s.page.as_deref()) {
            Some("settings") => Page::Settings,
            Some("search") => Page::Search,
            Some("wiki") => Page::Wiki,
            Some("relics") => Page::Relics,
            Some(_) => Page::Arsenal,
            None if launch.relic.is_some() && launch.warframe.is_none() => Page::Relics,
            None => Page::Arsenal,
        };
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
            saved_plan_inputs: PlanInputs::default(),
            reload_after_save: false,
            mission_types: Vec::new(),
            error: None,
            arsenal: arsenal::ArsenalPage::new(launch.warframe),
            relics: relics::RelicsPage::with_pending(launch.relic),
            search: Default::default(),
            resurgence: None,
            settings: Default::default(),
            wiki: Default::default(),
            resurgence_requested: Some(std::time::Instant::now()),
        }
    }

    fn handle_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::DataInfo(r) => {
                    if let Some(info) = self.ok(r) {
                        self.data.info = info;
                    }
                }
                Event::Refreshed(r) => {
                    self.data.refreshing = false;
                    if let Some(outcome) = self.ok(r) {
                        self.data.info = Some(outcome.info().clone());
                        if matches!(outcome, RefreshOutcome::Updated(_)) {
                            self.tasks.load_warframes();
                            self.tasks.load_relics();
                            self.tasks.load_mission_types();
                            self.arsenal.warframes.reload(&self.tasks);
                            self.relics.reload(&self.tasks);
                        }
                    }
                }
                Event::Warframes(r) => {
                    if let Some(list) = self.ok(r) {
                        self.arsenal.warframes.on_list(list, &self.tasks);
                    }
                }
                Event::Plan { warframe, result } => {
                    self.arsenal.warframes.on_plan(warframe, result)
                }
                Event::Relics(r) => {
                    if let Some(list) = self.ok(r) {
                        self.relics.on_list(list, &self.tasks);
                    }
                }
                Event::Relic { relic, result } => self.relics.on_detail(relic, result),
                Event::Preferences(r) => {
                    if let Some(p) = self.ok(r) {
                        self.arsenal.warframes.hide_vaulted = p.hide_vaulted_warframes;
                        self.relics.hide_vaulted = p.hide_vaulted_relics;
                        self.arsenal.warframes.order = p.warframe_list_order;
                        self.relics.order = p.relic_list_order;
                        self.saved_plan_inputs = PlanInputs::from_preferences(&p);
                        self.prefs = p;
                        self.prefs_loaded = true;
                        self.settings.on_preferences_loaded();
                    }
                }
                Event::PreferencesSaved(r) => {
                    if self.ok(r).is_some() && std::mem::take(&mut self.reload_after_save) {
                        self.arsenal.warframes.reload(&self.tasks);
                        self.relics.reload(&self.tasks);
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
        self.arsenal.warframes.resurgence = r.clone();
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
            Nav::Warframe(w) => {
                self.page = Page::Arsenal;
                self.arsenal.current_tab = arsenal::ArsenalTab::Warframes;
                self.arsenal.warframes.select(&w, &self.tasks);
            }
            Nav::Relic(r) => {
                self.page = Page::Relics;
                self.relics.select(&r, &self.tasks);
            }
        }
    }

    /// Debug screenshots: everything the page needs has loaded.
    fn screenshot_ready(&self) -> bool {
        self.prefs_loaded
            && !self.data.refreshing
            && self.arsenal.warframes.is_settled()
            && self.relics.is_settled()
            && self.relics.resurgence_checked()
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

    /// The lists own their "Hide vaulted" checkboxes and "Sort" dropdowns; save them
    /// when they change.
    fn sync_page_preferences(&mut self) {
        let warframes = &self.arsenal.warframes;
        let relics = &self.relics;
        let changed = warframes.hide_vaulted != self.prefs.hide_vaulted_warframes
            || relics.hide_vaulted != self.prefs.hide_vaulted_relics
            || warframes.order != self.prefs.warframe_list_order
            || relics.order != self.prefs.relic_list_order;
        if changed {
            self.prefs.hide_vaulted_warframes = warframes.hide_vaulted;
            self.prefs.hide_vaulted_relics = relics.hide_vaulted;
            self.prefs.warframe_list_order = warframes.order;
            self.prefs.relic_list_order = relics.order;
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
        let frame =
            egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(0, 4));
        let action = egui::Panel::left("nav")
            .resizable(false)
            .exact_size(width)
            .frame(frame)
            .show(ui, |ui| nav::sidebar(ui, self.page, t))
            .inner;
        if action.toggle {
            self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
            self.save_preferences();
        }
        if let Some(page) = action.page {
            self.page = page;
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
                ui.label(
                    egui::RichText::new(format!(
                        "Prime Resurgence: {} · until {}",
                        r.warframes.join(", "),
                        format::local_time(r.expiry)
                    ))
                    .color(gold),
                );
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
        self.handle_events();
        theme::apply(ui.ctx(), &self.prefs);
        self.check_resurgence_expiry(ui.ctx());
        let ready = self.screenshot_ready();
        if let Some(job) = &mut self.screenshot {
            job.tick(ui.ctx(), ready);
        }

        self.sidebar(ui);
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));

        // Pages with relic chances show "Refinement" and "Players" dropdowns that edit
        // these preferences.
        let chances_before = self.prefs.chances;
        let chances = &mut self.prefs.chances;

        let mut nav = None;
        match self.page {
            Page::Arsenal => nav = self.arsenal.show(ui, &self.tasks, chances),
            Page::Relics => {
                let warframe_names = &self.arsenal.warframes.names;
                nav = self.relics.show(ui, &self.tasks, warframe_names, chances);
            }
            Page::Search => {
                let players = &mut chances.squad_size;
                egui::CentralPanel::default()
                    .show(ui, |ui| self.search.show(ui, &self.tasks, players));
            }
            Page::Wiki => self.wiki.show(ui, &self.prefs.mission_types),
            Page::Settings => {
                let action = egui::CentralPanel::default()
                    .show(ui, |ui| {
                        self.settings
                            .show(ui, &mut self.prefs, &self.mission_types, &self.data)
                    })
                    .inner;
                match action {
                    SettingsAction::None => {}
                    SettingsAction::PreferencesChanged => self.save_preferences(),
                    SettingsAction::Refresh { force } => {
                        self.data.refreshing = true;
                        self.tasks.refresh(force);
                    }
                }
            }
        }
        if self.prefs.chances != chances_before {
            self.save_preferences();
        }
        self.sync_page_preferences();
        if let Some(nav) = nav {
            self.navigate(nav);
        }
    }
}
