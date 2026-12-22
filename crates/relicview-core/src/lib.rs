//! Everything RelicView does that isn't drawing a window: settings, the web API client,
//! the SQLite cache and the services that combine them. The GUI and CLI binaries are
//! thin front ends over this crate.

pub mod api;
pub mod config;
pub mod db;
pub mod logging;
pub mod models;
pub mod plan;
pub mod rarity;
pub mod resurgence;
pub mod rotations;
pub mod service;
pub mod squad;

#[cfg(feature = "clap")]
pub mod args;

pub use config::{AppConfig, AppDirs};
pub use models::{
    ChanceSettings, DataInfo, DropEntry, FarmOption, ListOrder, MissionOption, PartPlan,
    Preferences, Refinement, RelicDetail, RelicItem, RelicOption, RelicSummary, WarframePlan,
    WarframeSummary,
};
pub use resurgence::Resurgence;
pub use service::{RefreshOutcome, RelicService, SearchResult, Source};
