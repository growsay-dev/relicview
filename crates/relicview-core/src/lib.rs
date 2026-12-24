//! Everything RelicView does that isn't drawing a window: settings, the web API client,
//! the SQLite cache and the services that combine them. The GUI and CLI binaries are
//! thin front ends over this crate.

pub mod api;
pub mod config;
pub mod db;
pub mod images;
pub mod logging;
pub mod models;
pub mod non_primes;
pub mod plan;
pub mod preference_rows;
pub mod railjack;
pub mod rarity;
pub mod recipes;
pub mod resources;
pub mod resurgence;
pub mod reward_boards;
pub mod rotations;
pub mod service;
pub mod shared_lib;
pub mod squad;
pub mod update;
pub mod worldstate;

#[cfg(feature = "clap")]
pub mod args;

pub use config::{AppConfig, AppDirs};
pub use images::ItemImages;
pub use models::{
    ArsenalKind, ArsenalPlan, ArsenalShows, ChanceSettings, ColorChoices, DEFAULT_HISTORY_SIZE,
    DarkSectorMission, DataInfo, DropEntry, DropSource, EnemyDrop, EnemyLevels, FarmOption,
    HISTORY_SIZES, ItemCount, LastOpened, ListOrder, MarketPrice, MissionOption, NonPrimeSummary,
    PartDrop, PartPlan, PartRecipe, PlanetMission, Preferences, PrimeSummary, RecipeUse,
    Refinement, RelicDetail, RelicItem, RelicOption, RelicSummary, ResourceDetail, ResourceMission,
    ResourceMissionDrop, ResourceNeed, ResourceSpot, ResourceSummary, StackChance,
};
pub use resurgence::Resurgence;
pub use service::{RefreshOutcome, RelicService, SearchResult, Source};
