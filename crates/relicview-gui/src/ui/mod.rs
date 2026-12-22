//! The egui front end: an app shell with navigation, and one module per page.
//!
//! egui is immediate-mode: `ui` redraws everything every frame from `self`, so there are
//! no widget objects or listeners. Slow work runs in the background via [`tasks::Tasks`].

mod format;
mod screenshot;
mod search;
mod settings;
mod tasks;
mod warframes;

use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use relicview_core::{DataInfo, Preferences, RefreshOutcome, RelicService};
use tokio::runtime::Handle;

use settings::SettingsAction;
use tasks::{Event, Tasks};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Warframes,
    Search,
    Settings,
}

/// State of the local drop-table copy.
#[derive(Default)]
pub struct DataState {
    pub info: Option<DataInfo>,
    pub refreshing: bool,
}

pub struct RelicViewApp {
    tasks: Tasks,
    rx: Receiver<Event>,
    page: Page,
    data: DataState,
    prefs: Preferences,
    mission_types: Vec<String>,
    /// Latest problem worth showing in the status bar.
    error: Option<String>,
    warframes: warframes::WarframesPage,
    search: search::SearchPage,
    screenshot: Option<screenshot::ScreenshotJob>,
}

impl RelicViewApp {
    pub fn new(
        rt: Handle,
        ctx: egui::Context,
        service: RelicService,
        initial_warframe: Option<String>,
    ) -> Self {
        let (tx, rx) = channel();
        let tasks = Tasks::new(rt, tx, ctx, service);

        // Show whatever is already in the database right away, then check for new data.
        tasks.run(|s| async move { Event::DataInfo(s.data_info().await) });
        tasks.run(|s| async move { Event::Preferences(s.preferences().await) });
        tasks.load_mission_types();
        tasks.load_warframes();
        tasks.refresh(false);

        let screenshot = screenshot::ScreenshotJob::from_env();
        let page = match screenshot.as_ref().and_then(|s| s.page.as_deref()) {
            Some("settings") => Page::Settings,
            Some("search") => Page::Search,
            _ => Page::Warframes,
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
            mission_types: Vec::new(),
            error: None,
            warframes: warframes::WarframesPage::with_pending(initial_warframe),
            search: Default::default(),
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
                            self.tasks.load_mission_types();
                            self.warframes.reload(&self.tasks);
                        }
                    }
                }
                Event::Warframes(r) => {
                    if let Some(list) = self.ok(r) {
                        self.warframes.on_list(list, &self.tasks);
                    }
                }
                Event::Plan { warframe, result } => self.warframes.on_plan(warframe, result),
                Event::Preferences(r) => {
                    if let Some(p) = self.ok(r) {
                        self.prefs = p;
                    }
                }
                Event::PreferencesSaved(r) => {
                    if self.ok(r).is_some() {
                        self.warframes.reload(&self.tasks);
                    }
                }
                Event::MissionTypes(r) => {
                    if let Some(t) = self.ok(r) {
                        self.mission_types = t;
                    }
                }
                Event::Search(r) => self.search.on_result(r),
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

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.heading("RelicView");
        ui.add_space(8.0);
        for (page, label) in [
            (Page::Warframes, "Warframes"),
            (Page::Search, "Search"),
            (Page::Settings, "Settings"),
        ] {
            ui.selectable_value(&mut self.page, page, label);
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_events();
        if let Some(job) = &mut self.screenshot {
            let ready = !self.data.refreshing && self.warframes.is_settled();
            job.tick(ui.ctx(), ready);
        }

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(130.0)
            .show(ui, |ui| self.nav(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));

        match self.page {
            Page::Warframes => self.warframes.show(ui, &self.tasks),
            Page::Search => {
                egui::CentralPanel::default().show(ui, |ui| self.search.show(ui, &self.tasks));
            }
            Page::Settings => {
                let action = egui::CentralPanel::default()
                    .show(ui, |ui| {
                        settings::show(ui, &mut self.prefs, &self.mission_types, &self.data)
                    })
                    .inner;
                match action {
                    SettingsAction::None => {}
                    SettingsAction::PreferencesChanged => {
                        let prefs = self.prefs.clone();
                        self.tasks.run(|s| async move {
                            Event::PreferencesSaved(s.set_preferences(&prefs).await)
                        });
                    }
                    SettingsAction::Refresh { force } => {
                        self.data.refreshing = true;
                        self.tasks.refresh(force);
                    }
                }
            }
        }
    }
}
