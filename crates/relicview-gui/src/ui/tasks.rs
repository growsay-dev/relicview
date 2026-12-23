//! Running async work off the UI thread.
//!
//! The UI never waits: it calls [`Tasks::run`], the future runs on the tokio runtime, and
//! the [`Event`] it produces arrives through a channel that the app drains once per frame.

use std::future::Future;
use std::sync::mpsc::Sender;

use eframe::egui;
use relicview_core::update::{Release, Restart, Updater};
use relicview_core::{
    DataInfo, Preferences, PrimePlan, PrimeSummary, RefreshOutcome, RelicDetail, RelicService,
    RelicSummary, ResourceDetail, ResourceSummary, Resurgence, SearchResult,
};
use tokio::runtime::Handle;

use super::images::ImageCache;
use super::update::CheckTrigger;

/// Results of background work, sent back to the UI.
pub enum Event {
    DataInfo(anyhow::Result<Option<DataInfo>>),
    Refreshed(anyhow::Result<RefreshOutcome>),
    /// Every Prime warframe and weapon, for the Arsenal tabs.
    Primes(anyhow::Result<Vec<PrimeSummary>>),
    Plan {
        prime: String,
        result: anyhow::Result<PrimePlan>,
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
    /// Whether new crafting recipes were downloaded.
    RecipesRefreshed(anyhow::Result<bool>),
    Resources(anyhow::Result<Vec<ResourceSummary>>),
    Resource {
        resource: String,
        result: anyhow::Result<Box<ResourceDetail>>,
    },
    /// The latest release, if it's newer than this build.
    UpdateChecked {
        trigger: CheckTrigger,
        result: anyhow::Result<Option<Release>>,
    },
    /// An update was downloaded and installed (Windows: its installer is ready to run).
    UpdateInstalled(anyhow::Result<Restart>),
}

#[derive(Clone)]
pub struct Tasks {
    rt: Handle,
    tx: Sender<Event>,
    ctx: egui::Context,
    service: RelicService,
    /// Item pictures. Kept here because every page already receives `Tasks`.
    pub images: ImageCache,
    /// App updates from GitHub releases.
    pub updater: Updater,
}

impl Tasks {
    pub fn new(
        rt: Handle,
        tx: Sender<Event>,
        ctx: egui::Context,
        service: RelicService,
        updater: Updater,
    ) -> Self {
        let images = ImageCache::new(rt.clone(), ctx.clone(), service.clone());
        Self {
            rt,
            tx,
            ctx,
            service,
            images,
            updater,
        }
    }

    /// Like [`Tasks::run`], for work that needs the updater instead of the service.
    fn run_update<F, Fut>(&self, job: F)
    where
        F: FnOnce(Updater) -> Fut,
        Fut: Future<Output = Event> + Send + 'static,
    {
        let fut = job(self.updater.clone());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.rt.spawn(async move {
            let _ = tx.send(fut.await);
            ctx.request_repaint();
        });
    }

    /// Delete files left over from the last update (nothing is reported back).
    pub fn clean_up_update_files(&self) {
        let updater = self.updater.clone();
        self.rt.spawn(async move { updater.clean_up().await });
    }

    pub fn check_for_update(&self, trigger: CheckTrigger) {
        self.run_update(move |u| async move {
            let result = u.check().await;
            Event::UpdateChecked { trigger, result }
        });
    }

    pub fn install_update(&self, release: Release) {
        self.run_update(|u| async move { Event::UpdateInstalled(u.install(&release).await) });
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

    pub fn load_primes(&self) {
        self.run(|s| async move { Event::Primes(s.prime_summaries().await) });
    }

    pub fn load_plan(&self, prime: String) {
        self.run(|s| async move {
            let result = s.prime_plan(&prime, None).await;
            Event::Plan { prime, result }
        });
    }

    pub fn load_relics(&self) {
        self.run(|s| async move { Event::Relics(s.relics().await) });
    }

    pub fn load_resources(&self) {
        self.run(|s| async move { Event::Resources(s.resources().await) });
    }

    pub fn load_resource(&self, resource: String) {
        self.run(|s| async move {
            let result = s.resource_detail(&resource).await.map(Box::new);
            Event::Resource { resource, result }
        });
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

    /// Download the crafting recipes if they're missing or a week old.
    pub fn refresh_recipes(&self) {
        self.run(|s| async move { Event::RecipesRefreshed(s.refresh_recipes().await) });
    }
}
