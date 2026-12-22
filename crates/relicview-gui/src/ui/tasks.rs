//! Running async work off the UI thread.
//!
//! The UI never waits: it calls [`Tasks::run`], the future runs on the tokio runtime, and
//! the [`Event`] it produces arrives through a channel that the app drains once per frame.

use std::future::Future;
use std::sync::mpsc::Sender;

use eframe::egui;
use relicview_core::{
    DataInfo, Preferences, RefreshOutcome, RelicDetail, RelicService, RelicSummary, Resurgence,
    SearchResult, WarframePlan, WarframeSummary,
};
use tokio::runtime::Handle;

/// Results of background work, sent back to the UI.
pub enum Event {
    DataInfo(anyhow::Result<Option<DataInfo>>),
    Refreshed(anyhow::Result<RefreshOutcome>),
    Warframes(anyhow::Result<Vec<WarframeSummary>>),
    Plan {
        warframe: String,
        result: anyhow::Result<WarframePlan>,
    },
    Relics(anyhow::Result<Vec<RelicSummary>>),
    Relic {
        relic: String,
        result: anyhow::Result<Box<RelicDetail>>,
    },
    Preferences(anyhow::Result<Preferences>),
    PreferencesSaved(anyhow::Result<()>),
    MissionTypes(anyhow::Result<Vec<String>>),
    Search(anyhow::Result<SearchResult>),
    Resurgence(anyhow::Result<Option<Resurgence>>),
}

#[derive(Clone)]
pub struct Tasks {
    rt: Handle,
    tx: Sender<Event>,
    ctx: egui::Context,
    service: RelicService,
}

impl Tasks {
    pub fn new(rt: Handle, tx: Sender<Event>, ctx: egui::Context, service: RelicService) -> Self {
        Self {
            rt,
            tx,
            ctx,
            service,
        }
    }

    /// Run `job` with the service in the background and deliver its event.
    pub fn run<F, Fut>(&self, job: F)
    where
        F: FnOnce(RelicService) -> Fut,
        Fut: Future<Output = Event> + Send + 'static,
    {
        let fut = job(self.service.clone());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.rt.spawn(async move {
            let _ = tx.send(fut.await);
            ctx.request_repaint(); // wake the UI so it picks up the event
        });
    }

    pub fn load_warframes(&self) {
        self.run(|s| async move { Event::Warframes(s.warframe_summaries().await) });
    }

    pub fn load_plan(&self, warframe: String) {
        self.run(|s| async move {
            let result = s.warframe_plan(&warframe, None).await;
            Event::Plan { warframe, result }
        });
    }

    pub fn load_relics(&self) {
        self.run(|s| async move { Event::Relics(s.relics().await) });
    }

    pub fn load_relic(&self, relic: String) {
        self.run(|s| async move {
            let result = s.relic_detail(&relic, None).await.map(Box::new);
            Event::Relic { relic, result }
        });
    }

    pub fn save_preferences(&self, prefs: Preferences) {
        self.run(|s| async move { Event::PreferencesSaved(s.set_preferences(&prefs).await) });
    }

    pub fn load_resurgence(&self) {
        self.run(|s| async move { Event::Resurgence(s.resurgence().await) });
    }

    pub fn load_mission_types(&self) {
        self.run(|s| async move { Event::MissionTypes(s.mission_types().await) });
    }

    pub fn refresh(&self, force: bool) {
        self.run(move |s| async move { Event::Refreshed(s.refresh_drop_data(force).await) });
    }
}
