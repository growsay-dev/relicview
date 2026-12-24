//! Running async work off the UI thread.
//!
//! The UI never waits: it calls [`Tasks::run`], the future runs on the tokio runtime, and
//! the [`Event`] it produces arrives through a channel that the app drains once per frame.

use std::future::Future;
use std::sync::mpsc::Sender;

use eframe::egui;
use relicview_core::update::{Release, Restart, Updater};
use relicview_core::{
    ArsenalPlan, DataInfo, NonPrimeSummary, Preferences, PrimeSummary, RefreshOutcome, RelicDetail,
    RelicService, RelicSummary, ResourceDetail, ResourceSummary, Resurgence, SearchResult,
};
use tokio::runtime::Handle;

use super::shared_lib::images::ImageCache;
use super::shared_lib::sections;
use super::update::CheckTrigger;

/// Every warframe and weapon, for the Arsenal tabs.
pub struct ArsenalLists {
    /// The Primes whose parts come from relics.
    pub primes: Vec<PrimeSummary>,
    /// The rest (see [`relicview_core::NonPrimeSummary`]). Empty until the recipes are
    /// downloaded.
    pub non_primes: Vec<NonPrimeSummary>,
}

/// Results of background work, sent back to the UI.
pub enum Event {
    DataInfo(anyhow::Result<Option<DataInfo>>),
    Refreshed(anyhow::Result<RefreshOutcome>),
    /// Every warframe and weapon, for the Arsenal tabs.
    ArsenalLists(anyhow::Result<ArsenalLists>),
    Plan {
        prime: String,
        result: anyhow::Result<ArsenalPlan>,
    },
    Relics(anyhow::Result<Vec<RelicSummary>>),
    Relic {
        relic: String,
        result: anyhow::Result<Box<RelicDetail>>,
    },
    /// Boxed: with a color for every role, the preferences are much bigger than the
    /// other events.
    Preferences(anyhow::Result<Box<Preferences>>),
    PreferencesSaved(anyhow::Result<()>),
    /// The remembered open/closed states of expandable sections.
    SectionStates(anyhow::Result<std::collections::BTreeMap<String, bool>>),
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
    /// The live game state, for the Game state page.
    /// Boxed: it is much bigger than the other events.
    WorldState(anyhow::Result<Box<relicview_core::worldstate::WorldState>>),
    /// What the bounties the game picks itself can reward (Bounties tab).
    RewardBoards(anyhow::Result<Vec<relicview_core::reward_boards::RewardBoard>>),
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
    /// Section states to save, in click order (see [`Tasks::save_section_states`]).
    section_writes: tokio::sync::mpsc::UnboundedSender<sections::Write>,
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
        let section_writes = spawn_section_writer(&rt, service.clone());
        Self {
            rt,
            tx,
            ctx,
            service,
            images,
            updater,
            section_writes,
        }
    }

    /// Like [`Tasks::run`], for work that needs the updater instead of the service.
    fn run_update<F, Fut>(&self, job: F)
    where
        F: FnOnce(Updater) -> Fut,
        Fut: Future<Output = Event> + Send + 'static,
    {
        self.deliver(job(self.updater.clone()));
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
        self.deliver(job(self.service.clone()));
    }

    /// Run `work` in the background, then send the UI its event and wake the UI so it
    /// picks the event up.
    fn deliver(&self, work: impl Future<Output = Event> + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.rt.spawn(async move {
            // Fails only if the UI has stopped listening, i.e. the app is closing.
            let _ = tx.send(work.await);
            ctx.request_repaint();
        });
    }

    pub fn load_arsenal_lists(&self) {
        self.run(|s| async move {
            let lists = async {
                anyhow::Ok(ArsenalLists {
                    primes: s.prime_summaries().await?,
                    non_primes: s.non_prime_summaries().await?,
                })
            };
            Event::ArsenalLists(lists.await)
        });
    }

    pub fn load_plan(&self, prime: String) {
        self.run(|s| async move {
            let result = s.arsenal_plan(&prime, None).await;
            Event::Plan { prime, result }
        });
    }

    pub fn load_world_state(&self) {
        self.run(|s| async move { Event::WorldState(s.world_state().await.map(Box::new)) });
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

    pub fn load_reward_boards(&self) {
        self.run(|s| async move { Event::RewardBoards(s.reward_boards().await) });
    }

    pub fn load_section_states(&self) {
        self.run(|s| async move { Event::SectionStates(s.section_states().await) });
    }

    /// Save opened and closed sections in the background.
    pub fn save_section_states(&self, writes: Vec<sections::Write>) {
        for write in writes {
            // Fails only if the writer has stopped, i.e. the app is closing.
            let _ = self.section_writes.send(write);
        }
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

/// One background task that saves section states one after another, so two quick clicks
/// on the same section are saved in the order they were made. A failed save is only
/// logged: the state is still right in memory for this run.
fn spawn_section_writer(
    rt: &Handle,
    service: RelicService,
) -> tokio::sync::mpsc::UnboundedSender<sections::Write> {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<sections::Write>();
    rt.spawn(async move {
        while let Some(write) = receiver.recv().await {
            let result = match &write {
                sections::Write::Set { key, open } => service.set_section_state(key, *open).await,
                sections::Write::ClearAll => service.clear_section_states().await,
            };
            if let Err(e) = result {
                tracing::warn!("couldn't save a section's state ({write:?}): {e:#}");
            }
        }
    });
    sender
}
