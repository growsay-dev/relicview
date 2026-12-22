//! Use cases shared by every front end (the "service layer").

use anyhow::Result;

use crate::api::{DropDataClient, WarframeStatClient};
use crate::config::{AppConfig, AppDirs};
use crate::db::Database;
use crate::models::{
    ChanceSettings, DataInfo, DropEntry, Preferences, RelicDetail, RelicSummary, WarframePlan,
    WarframeSummary,
};
use crate::plan;
use crate::resurgence::Resurgence;

const PREFERENCES_KEY: &str = "preferences";
const RESURGENCE_KEY: &str = "resurgence";
/// Cache key used by earlier versions (raw trader JSON); removed on open.
const OLD_RESURGENCE_KEY: &str = "resurgence_raw";

/// Version of how downloaded drop data is turned into the local tables. Bump it when the
/// import changes (e.g. a fix to the data), so existing databases import the data again
/// even though the download itself hasn't changed.
///
/// - 1: the first versions.
/// - 2: relic rarities are worked out from the chances (see [`crate::rarity`]).
const IMPORT_VERSION: &str = "2";
const IMPORT_VERSION_KEY: &str = "import_version";

/// Cheap to clone: every field is a handle to a shared pool.
#[derive(Clone)]
pub struct RelicService {
    api: WarframeStatClient,
    drops: DropDataClient,
    db: Database,
}

/// Result of checking for new drop data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshOutcome {
    /// The local copy already matches the published hash.
    UpToDate(DataInfo),
    /// New data was downloaded and imported.
    Updated(DataInfo),
}

impl RefreshOutcome {
    pub fn info(&self) -> &DataInfo {
        match self {
            Self::UpToDate(i) | Self::Updated(i) => i,
        }
    }
}

/// Where search results came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Fresh from the API (and now cached).
    Live,
    /// The API failed; results are whatever was cached before.
    Cache { reason: String },
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub drops: Vec<DropEntry>,
    pub source: Source,
}

impl RelicService {
    /// Open the database (creating the data dir if needed) and build the API client.
    pub async fn open(cfg: &AppConfig, dirs: &AppDirs) -> Result<Self> {
        std::fs::create_dir_all(&dirs.data_dir)?;
        let db = Database::open(&dirs.data_dir, &cfg.db).await?;
        let api = WarframeStatClient::new(&cfg.api)?;
        let drops = DropDataClient::new(&cfg.api)?;
        db.delete_meta(OLD_RESURGENCE_KEY).await?;
        Ok(Self { api, drops, db })
    }

    /// Fetch from the API, cache the rows, then answer from the cache.
    /// If the API is unreachable, fall back to whatever is already cached.
    pub async fn search(&self, query: &str) -> Result<SearchResult> {
        let source = match self.api.search_drops(query).await {
            Ok(drops) => {
                self.db.upsert_drops(&drops).await?;
                Source::Live
            }
            Err(e) => {
                tracing::warn!("API request failed, using cache: {e:#}");
                Source::Cache {
                    reason: format!("{e:#}"),
                }
            }
        };
        let drops = self.db.search_drops(query).await?;
        Ok(SearchResult { drops, source })
    }

    /// Answer from the local cache only, with no network access.
    pub async fn search_cached(&self, query: &str) -> Result<Vec<DropEntry>> {
        self.db.search_drops(query).await
    }

    // ---- Drop data ----

    /// Download the full drop tables if they changed since the last import
    /// (or always, with `force`).
    pub async fn refresh_drop_data(&self, force: bool) -> Result<RefreshOutcome> {
        let remote = self.drops.info().await?;
        let same_download = self.db.data_info().await?.as_ref() == Some(&remote);
        let same_import =
            self.db.meta(IMPORT_VERSION_KEY).await?.as_deref() == Some(IMPORT_VERSION);
        if !force && same_download && same_import {
            return Ok(RefreshOutcome::UpToDate(remote));
        }
        tracing::info!("downloading drop data {}", remote.hash);
        let mut data = self.drops.all().await?;
        data.info = Some(remote.clone());
        self.db.replace_drop_data(&data).await?;
        self.db.set_meta(IMPORT_VERSION_KEY, IMPORT_VERSION).await?;
        tracing::info!(
            "imported {} missions and {} relic tables",
            data.missions.len(),
            data.relics.len()
        );
        Ok(RefreshOutcome::Updated(remote))
    }

    /// Version of the local drop data, `None` before the first download.
    pub async fn data_info(&self) -> Result<Option<DataInfo>> {
        self.db.data_info().await
    }

    /// Prime warframes that have parts in relics, e.g. "Volt Prime", sorted.
    pub async fn warframes(&self) -> Result<Vec<String>> {
        let items = self.db.relic_items_like("% Prime Neuroptics%").await?;
        let mut names: Vec<String> = items
            .iter()
            .filter_map(|i| plan::warframe_from_neuroptics(i))
            .collect();
        names.sort();
        names.dedup();
        Ok(names)
    }

    /// Every Prime warframe with how many of its parts can currently be farmed.
    pub async fn warframe_summaries(&self) -> Result<Vec<WarframeSummary>> {
        let names = self.warframes().await?;
        let items: Vec<String> = self
            .db
            .relic_items_like("% Prime %")
            .await?
            .into_iter()
            .filter(|i| plan::warframe_for_part(i, &names).is_some())
            .collect();
        let rows = self.db.relic_rewards_for_items(&items).await?;
        let vaulted = self
            .db
            .relic_list()
            .await?
            .into_iter()
            .filter(|(_, _, vaulted)| *vaulted)
            .map(|(name, _, _)| name)
            .collect();
        let prime_legends_relics = self
            .db
            .relics_dropped_on_planet(plan::PRIME_LEGENDS_PLANET)
            .await?;
        Ok(plan::warframe_summaries(
            &names,
            &rows,
            &vaulted,
            &prime_legends_relics,
        ))
    }

    /// Relics for each of `warframe`'s parts, with the ideal and preferred mission for each.
    /// `chances` overrides the saved squad size and refinement for this plan only; `None`
    /// uses the saved ones.
    pub async fn warframe_plan(
        &self,
        warframe: &str,
        chances: Option<ChanceSettings>,
    ) -> Result<WarframePlan> {
        let prefs = self.preferences_with_chances(chances).await?;
        let items: Vec<String> = self
            .db
            .relic_items_like(&format!("{warframe} %"))
            .await?
            .into_iter()
            .filter(|i| plan::part_label(warframe, i).is_some())
            .collect();
        let rows = self.db.relic_rewards_for_items(&items).await?;
        let mut relics: Vec<String> = rows.iter().map(|r| r.relic.clone()).collect();
        relics.sort();
        relics.dedup();
        let sources = self.db.relic_sources(&relics).await?;
        Ok(plan::build(warframe, &rows, &sources, &prefs))
    }

    /// Every relic, in natural order (Lith A2 before Lith A10), marking vaulted ones.
    pub async fn relics(&self) -> Result<Vec<RelicSummary>> {
        let prime_legends_relics = self
            .db
            .relics_dropped_on_planet(plan::PRIME_LEGENDS_PLANET)
            .await?;
        let mut relics: Vec<RelicSummary> = self
            .db
            .relic_list()
            .await?
            .into_iter()
            .map(|(name, tier, vaulted)| RelicSummary {
                prime_legends: prime_legends_relics.contains(&name),
                name,
                tier,
                vaulted,
            })
            .collect();
        plan::sort_relics(&mut relics);
        Ok(relics)
    }

    /// Contents of a relic (e.g. "Axi A6 Relic") and where to farm it. `chances` works as
    /// in [`Self::warframe_plan`].
    pub async fn relic_detail(
        &self,
        relic: &str,
        chances: Option<ChanceSettings>,
    ) -> Result<RelicDetail> {
        let prefs = self.preferences_with_chances(chances).await?;
        let rows = self.db.relic_contents(relic).await?;
        anyhow::ensure!(!rows.is_empty(), "no relic named `{relic}`");
        let tier = relic
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_owned();
        let sources = self.db.relic_sources(&[relic.to_owned()]).await?;
        Ok(plan::relic_detail(relic, &tier, &rows, &sources, &prefs))
    }

    /// The current Prime Resurgence rotation, with its relics' real names. Fetches the live
    /// state and caches it; if the API is unreachable, falls back to the cached copy.
    /// `None` if no rotation is active.
    pub async fn resurgence(&self) -> Result<Option<Resurgence>> {
        let cached: Option<Resurgence> = self
            .db
            .meta(RESURGENCE_KEY)
            .await?
            .and_then(|json| serde_json::from_str(&json).ok());
        let r = match self.fetch_resurgence(cached.as_ref()).await {
            Ok(r) => {
                self.db
                    .set_meta(RESURGENCE_KEY, &serde_json::to_string(&r)?)
                    .await?;
                Some(r)
            }
            Err(e) => {
                tracing::warn!("Prime Resurgence request failed, using cache: {e:#}");
                cached
            }
        };
        Ok(r.filter(|r| r.is_active(jiff::Timestamp::now())))
    }

    async fn fetch_resurgence(&self, cached: Option<&Resurgence>) -> Result<Resurgence> {
        let known = self.warframes().await?;
        let mut r = crate::resurgence::parse(&self.api.vault_trader().await?, &known)?;
        // Same rotation as the cache: its relic names are still right.
        if let Some(c) = cached.filter(|c| c.relic_ids == r.relic_ids && !c.relics.is_empty()) {
            r.relics = c.relics.clone();
            return Ok(r);
        }
        let mut found = Vec::new();
        for term in r.item_search_terms() {
            match self.api.items_by_unique_name(&term).await {
                Ok(json) => found.push(json),
                // The rotation's warframes are still worth showing without its relics.
                Err(e) => tracing::warn!("couldn't look up Resurgence relics: {e:#}"),
            }
        }
        r.resolve_relics(&found)?;
        Ok(r)
    }

    /// Mission types that drop relics, for the preferences screen.
    pub async fn mission_types(&self) -> Result<Vec<String>> {
        self.db.relic_mission_types().await
    }

    // ---- Preferences ----

    pub async fn preferences(&self) -> Result<Preferences> {
        Ok(match self.db.preference(PREFERENCES_KEY).await? {
            Some(json) => serde_json::from_str(&json)?,
            None => Preferences::default(),
        })
    }

    /// The saved preferences, with the chance settings replaced when some are given.
    async fn preferences_with_chances(
        &self,
        chances: Option<ChanceSettings>,
    ) -> Result<Preferences> {
        let mut prefs = self.preferences().await?;
        if let Some(chances) = chances {
            prefs.chances = chances;
        }
        Ok(prefs)
    }

    pub async fn set_preferences(&self, prefs: &Preferences) -> Result<()> {
        self.db
            .set_preference(PREFERENCES_KEY, &serde_json::to_string(prefs)?)
            .await
    }
}
