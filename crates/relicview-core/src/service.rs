//! Use cases shared by every front end (the "service layer").

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use anyhow::Result;
use jiff::{SignedDuration, Timestamp};

use crate::api::{DropDataClient, PublicExportClient, WarframeStatClient};
use crate::config::{AppConfig, AppDirs};
use crate::db::Database;
use crate::images::ItemImages;
use crate::models::{
    ArsenalKind, ArsenalPlan, ChanceSettings, DataInfo, DropEntry, EnemyLevels, ItemCount,
    NonPrimeSummary, PartRecipe, PlanetMission, Preferences, PrimeSummary, RecipeUse, RelicDetail,
    RelicSummary, ResourceDetail, ResourceSummary,
};
use crate::non_primes;
use crate::plan;
use crate::preference_rows;
use crate::railjack::node_without_suffix;
use crate::recipes::{
    PrimeWeapon, Recipes, items_from_export, node_levels_from_export, weapon_kind,
};
use crate::resources::FarmSources;
use crate::resurgence::Resurgence;
use crate::reward_boards::{self, RewardBoard};
use crate::worldstate::WorldState;

const WORLD_STATE_KEY: &str = "world_state";
const RESURGENCE_KEY: &str = "resurgence";
/// Cache key used by earlier versions (raw trader JSON); removed on open.
const OLD_RESURGENCE_KEY: &str = "resurgence_raw";

/// Version of how downloaded drop data is turned into the local tables. Bump it when the
/// import changes (e.g. a fix to the data), so existing databases import the data again
/// even though the download itself hasn't changed.
///
/// - 1: the first versions.
/// - 2: relic rarities are worked out from the chances (see [`crate::rarity`]).
/// - 3: resources that enemies drop are imported too (see [`crate::resources`]).
/// - 4: bounty reward tables are imported too (see [`crate::reward_boards`]).
const IMPORT_VERSION: &str = "5";
const IMPORT_VERSION_KEY: &str = "import_version";

/// Cache key and lifetime of the crafting recipes ([`Recipes`]).
const RECIPES_KEY: &str = "recipes";
const RECIPES_MAX_AGE: SignedDuration = SignedDuration::from_hours(7 * 24);

/// Cache key and lifetime of the item picture list ([`ItemImages`]).
const ITEM_IMAGES_KEY: &str = "item_images";
const ITEM_IMAGES_MAX_AGE: SignedDuration = SignedDuration::from_hours(7 * 24);

/// Every PNG file starts with these bytes.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Cheap to clone: every field is a handle to a shared pool.
#[derive(Clone)]
pub struct RelicService {
    api: WarframeStatClient,
    drops: DropDataClient,
    db: Database,
    /// Digital Extremes' game data export, for crafting recipes.
    public_export: PublicExportClient,
    /// Where downloaded item pictures are kept.
    images_dir: PathBuf,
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
        let public_export = PublicExportClient::new(&cfg.api)?;
        db.delete_meta(OLD_RESURGENCE_KEY).await?;
        Ok(Self {
            api,
            drops,
            db,
            public_export,
            images_dir: dirs.data_dir.join("images"),
        })
    }

    /// Fetch from the API, cache the rows, then answer from the cache.
    /// If the API is unreachable, fall back to whatever is already cached.
    pub async fn search(&self, query: &str) -> Result<SearchResult> {
        let source = match self.api.search_drops(query).await {
            Ok(mut drops) => {
                // "Venus/…" -> "Venus Proxima/…" for Railjack missions.
                let railjack_nodes = self.db.railjack_nodes().await?;
                for drop in &mut drops {
                    drop.place = railjack_nodes.place_name(&drop.place);
                }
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
    /// Whether the stored drop data was imported by this version of RelicView's import
    /// (see `IMPORT_VERSION`). If not, [`Self::refresh_drop_data`] imports it again.
    pub async fn import_is_current(&self) -> Result<bool> {
        Ok(self.db.meta(IMPORT_VERSION_KEY).await?.as_deref() == Some(IMPORT_VERSION))
    }

    pub async fn refresh_drop_data(&self, force: bool) -> Result<RefreshOutcome> {
        let remote = self.drops.info().await?;
        let same_download = self.db.data_info().await?.as_ref() == Some(&remote);
        if !force && same_download && self.import_is_current().await? {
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

    /// Every Prime warframe and weapon that relics hold parts of, e.g. "Volt Prime", with
    /// its kind.
    ///
    /// Warframes are the Primes with Neuroptics. Which Primes are primary, secondary or
    /// melee weapons comes from the recipes (see [`Recipes::weapons`]), so until those are
    /// downloaded only warframes are listed. Sentinels, arch-guns and the like aren't
    /// listed.
    pub async fn primes(&self) -> Result<BTreeMap<String, ArsenalKind>> {
        let items = self.db.relic_items_like("% Prime %").await?;
        let mut primes = BTreeMap::new();
        for item in &items {
            if let Some(warframe) = plan::warframe_from_neuroptics(item) {
                primes.insert(warframe, ArsenalKind::Warframe);
            }
        }
        let recipes = self.cached_recipes().await?;
        let weapon_kinds: HashMap<&str, ArsenalKind> = recipes
            .iter()
            .flat_map(|r| &r.weapons)
            .map(|w| (w.name.as_str(), w.kind))
            .collect();
        for item in &items {
            if let Some(prime) = plan::prime_of_part(item)
                && let Some(&kind) = weapon_kinds.get(prime.as_str())
            {
                primes.entry(prime).or_insert(kind);
            }
        }
        Ok(primes)
    }

    /// Every Prime warframe and weapon with how many of its parts can currently be farmed.
    pub async fn prime_summaries(&self) -> Result<Vec<PrimeSummary>> {
        let primes = self.primes().await?;
        let items: Vec<String> = self
            .db
            .relic_items_like("% Prime %")
            .await?
            .into_iter()
            .filter(|i| plan::prime_of_part(i).is_some_and(|p| primes.contains_key(&p)))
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
        Ok(plan::prime_summaries(
            &primes,
            &rows,
            &vaulted,
            &prime_legends_relics,
        ))
    }

    /// Relics for each of a Prime's parts (e.g. "Volt Prime" or "Braton Prime"), with the
    /// ideal and preferred mission for each, and what building each part costs. `chances`
    /// overrides the saved squad size and refinement for this plan only; `None` uses the
    /// saved ones.
    pub async fn arsenal_plan(
        &self,
        prime: &str,
        chances: Option<ChanceSettings>,
    ) -> Result<ArsenalPlan> {
        let prefs = self.preferences_with_chances(chances).await?;
        let Some(&kind) = self.primes().await?.get(prime) else {
            return self.non_prime_plan(prime, &prefs).await;
        };
        let items: Vec<String> = self
            .db
            .relic_items_like(&format!("{prime} %"))
            .await?
            .into_iter()
            .filter(|i| plan::part_label(prime, i).is_some())
            .collect();
        let rows = self.db.relic_rewards_for_items(&items).await?;
        let mut relics: Vec<String> = rows.iter().map(|r| r.relic.clone()).collect();
        relics.sort();
        relics.dedup();
        let sources = self.db.relic_sources(&relics).await?;
        let mut plan = plan::build(prime, kind, &rows, &sources, &prefs);
        self.add_recipes(&mut plan, &prefs).await?;
        Ok(plan)
    }

    /// Every warframe and weapon that relics don't hold parts of (see
    /// [`crate::recipes::non_primes`]), by name, and whether any of its parts is in the
    /// drop tables. Empty until the recipes are downloaded.
    pub async fn non_prime_summaries(&self) -> Result<Vec<NonPrimeSummary>> {
        let Some(recipes) = self.cached_recipes().await? else {
            return Ok(Vec::new());
        };
        let dropped = self.db.dropped_items().await?;
        let mut summaries: Vec<NonPrimeSummary> = recipes
            .non_primes
            .iter()
            .map(|item| NonPrimeSummary {
                has_drops: non_primes::has_drops(
                    &non_primes::parts(&item.name, &recipes),
                    &dropped,
                ),
                name: item.name.clone(),
                kind: item.kind,
            })
            .collect();
        summaries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(summaries)
    }

    /// The plan for a non-Prime (see [`Self::non_prime_summaries`]): its parts, where
    /// each drops, and what building them takes.
    async fn non_prime_plan(&self, name: &str, prefs: &Preferences) -> Result<ArsenalPlan> {
        let recipes = self.cached_recipes().await?;
        let item = recipes
            .as_ref()
            .and_then(|r| r.non_primes.iter().find(|i| i.name == name));
        let (Some(recipes), Some(item)) = (&recipes, item) else {
            anyhow::bail!("no warframe or weapon named `{name}`");
        };
        let parts = non_primes::parts(name, recipes);
        let names: Vec<String> = parts.iter().flat_map(non_primes::drop_names).collect();
        let rows = self.db.drop_rows(&names).await?;
        let preferred = |game_mode: &str| prefs.mission_types.contains(game_mode);
        let mut plan = ArsenalPlan {
            name: item.name.clone(),
            kind: item.kind,
            from_relics: false,
            parts: parts
                .iter()
                .map(|part| non_primes::plan_part(part, &rows, &preferred))
                .collect(),
            total_recipe: None,
            preferred_types: prefs.mission_types.iter().cloned().collect(),
            chances: prefs.chances,
            market_price: self
                .item_images()
                .await?
                .and_then(|images| images.market_prices.get(name).copied()),
        };
        self.add_recipes(&mut plan, prefs).await?;
        Ok(plan)
    }

    // ---- Resources (the Wiki's Resources tab) ----

    /// Every resource RelicView knows about, by name, with how many Prime parts need it.
    pub async fn resources(&self) -> Result<Vec<ResourceSummary>> {
        let recipes = self.cached_recipes().await?;
        let names = self.resource_names(recipes.as_ref()).await?;
        let primes = self.primes().await?;
        let mut used_in: HashMap<&str, usize> = HashMap::new();
        if let Some(recipes) = &recipes {
            // Only Prime parts count; the recipes also hold the non-Primes'.
            let prime_parts = recipes.blueprints.iter().filter(|(blueprint, _)| {
                plan::prime_of_part(blueprint).is_some_and(|p| primes.contains_key(&p))
            });
            for (_, recipe) in prime_parts {
                for ingredient in recipe.resource_ingredients() {
                    *used_in.entry(ingredient.name.as_str()).or_default() += 1;
                }
            }
        }
        Ok(names
            .iter()
            .map(|name| ResourceSummary {
                used_in: used_in.get(name.as_str()).copied().unwrap_or(0),
                name: name.clone(),
            })
            .collect())
    }

    /// Everything known about one resource, e.g. "Neurodes": where it drops (planets,
    /// every mission reward and enemy, best first) and what needs it.
    pub async fn resource_detail(&self, resource: &str) -> Result<ResourceDetail> {
        let prefs = self.preferences().await?;
        let recipes = self.cached_recipes().await?;
        let wanted = [resource.to_owned()];
        let rewards = self.db.resource_rewards(&wanted).await?;
        let enemies = self.db.enemy_resource_drops(&wanted).await?;
        let missions = self.star_chart_missions(recipes.as_ref()).await?;
        let sources = FarmSources {
            rewards: &rewards,
            enemies: &enemies,
            missions: &missions,
        };
        let preferred = |game_mode: &str| prefs.mission_types.contains(game_mode);
        let farm = crate::resources::farm(resource, 0, &sources, &preferred);

        // Which Prime parts need it, and how many.
        let primes = self.primes().await?;
        let mut used_in = Vec::new();
        if let Some(recipes) = &recipes {
            for (blueprint, recipe) in &recipes.blueprints {
                let ingredients = recipe.resource_ingredients();
                let Some(ingredient) = ingredients.iter().find(|i| i.name == resource) else {
                    continue;
                };
                let Some(prime) = plan::prime_of_part(blueprint) else {
                    continue;
                };
                let Some(&kind) = primes.get(&prime) else {
                    continue;
                };
                let Some(part) = plan::part_label(&prime, blueprint) else {
                    continue;
                };
                used_in.push(RecipeUse {
                    part: part.to_owned(),
                    prime,
                    kind,
                    count: ingredient.count,
                });
            }
        }
        // Warframes first, then primary, secondary and melee weapons.
        used_in.sort_by(|a, b| {
            (a.kind, &a.prime)
                .cmp(&(b.kind, &b.prime))
                .then_with(|| plan::part_order_key(&a.part).cmp(&plan::part_order_key(&b.part)))
        });

        let planet = crate::resources::planet_resource(resource);
        Ok(ResourceDetail {
            name: resource.to_owned(),
            description: recipes
                .as_ref()
                .and_then(|r| r.resources.get(resource))
                .filter(|d| !d.is_empty())
                .cloned(),
            planet_rarity: planet.map(|p| p.rarity.to_owned()),
            planets: planet
                .map(|p| p.planets.iter().map(|s| s.to_string()).collect())
                .unwrap_or_default(),
            dark_sectors: crate::resources::dark_sectors_for(resource, &missions),
            suggested: farm.suggested,
            preferred: farm.preferred,
            missions: crate::resources::mission_drops(resource, &rewards),
            enemies: crate::resources::enemy_drops(resource, &enemies),
            used_in,
            preferred_types: prefs.mission_types.iter().cloned().collect(),
        })
    }

    /// The resources the Wiki lists. The drop data's enemy "resources" also include
    /// arcanes, Archon Shards and a skin, so only names DE's export calls a resource are
    /// kept (once the recipes, which hold that list, are downloaded).
    async fn resource_names(&self, recipes: Option<&Recipes>) -> Result<BTreeSet<String>> {
        let mut names = self.resource_candidates(recipes).await?;
        let known = recipes
            .map(|r| &r.resources)
            .filter(|known| !known.is_empty());
        if let Some(known) = known {
            names.retain(|name| known.contains_key(name));
        }
        Ok(names)
    }

    /// Names that might be resources: planet resources, everything a saved recipe needs,
    /// and everything enemies drop. Left out: Captura scenes, and "Region Resource", which
    /// stands for "the planet's resources" in the drop data.
    async fn resource_candidates(&self, recipes: Option<&Recipes>) -> Result<BTreeSet<String>> {
        let mut names: BTreeSet<String> = crate::resources::PLANET_RESOURCES
            .iter()
            .map(|r| r.name.to_owned())
            .collect();
        if let Some(recipes) = recipes {
            for recipe in recipes.blueprints.values() {
                names.extend(
                    recipe
                        .resource_ingredients()
                        .into_iter()
                        .map(|i| i.name.clone()),
                );
            }
        }
        let dropped = self.db.enemy_resource_names().await?;
        names.extend(
            dropped
                .into_iter()
                .filter(|name| name != "Region Resource" && !name.ends_with(" Scene")),
        );
        Ok(names)
    }

    // ---- Crafting recipes ----

    /// Give each part of `plan` its recipe, with where to farm each resource, and how
    /// many of it the warframe or weapon takes. Uses the recipes already downloaded (see
    /// [`Self::refresh_recipes`]); without them, parts keep no recipe.
    async fn add_recipes(&self, plan: &mut ArsenalPlan, prefs: &Preferences) -> Result<()> {
        let Some(recipes) = self.cached_recipes().await? else {
            return Ok(());
        };
        // The item's own blueprint lists its parts: how many of each it takes (two
        // Blades for Nami Skyla Prime), and other warframes or weapons it's built from
        // (two Bronco Primes for Akbronco Prime).
        let primes = self.primes().await?;
        let main_blueprint = format!("{} Blueprint", plan.name);
        let mut other_items = Vec::new();
        if let Some(main) = recipes.blueprints.get(&main_blueprint) {
            for ingredient in main.ingredients.iter().filter(|i| i.not_a_resource) {
                // A warframe's blueprint lists "Volt Prime Neuroptics", the part built from
                // the relic's "Volt Prime Neuroptics Blueprint".
                let part = plan.parts.iter_mut().find(|p| {
                    p.item == ingredient.name || p.item == format!("{} Blueprint", ingredient.name)
                });
                match part {
                    Some(part) => part.needed = ingredient.count,
                    None if plan::part_label(&plan.name, &ingredient.name).is_none() => {
                        other_items.push(ItemCount {
                            name: ingredient.name.clone(),
                            count: ingredient.count,
                            from_relics: primes.contains_key(&ingredient.name),
                        });
                    }
                    None => {}
                }
            }
        }

        let mut resources: Vec<String> = plan
            .parts
            .iter()
            .filter_map(|part| recipes.blueprints.get(&part.item))
            .flat_map(|recipe| recipe.resource_ingredients())
            .map(|i| i.name.clone())
            .collect();
        resources.sort();
        resources.dedup();
        let rewards = self.db.resource_rewards(&resources).await?;
        let enemies = self.db.enemy_resource_drops(&resources).await?;
        let missions = self.star_chart_missions(Some(&recipes)).await?;
        let sources = FarmSources {
            rewards: &rewards,
            enemies: &enemies,
            missions: &missions,
        };
        let preferred = |game_mode: &str| prefs.mission_types.contains(game_mode);

        for part in &mut plan.parts {
            let Some(recipe) = recipes.blueprints.get(&part.item) else {
                continue;
            };
            let resources = recipe
                .resource_ingredients()
                .into_iter()
                .map(|i| crate::resources::farm(&i.name, i.count, &sources, &preferred))
                .collect();
            let other_items = if part.item == main_blueprint {
                other_items.clone()
            } else {
                Vec::new()
            };
            part.recipe = Some(PartRecipe {
                credits: recipe.credits,
                resources,
                other_items,
            });
        }
        let part_recipes: Vec<&PartRecipe> = plan
            .parts
            .iter()
            .filter_map(|p| p.recipe.as_ref())
            .collect();
        plan.total_recipe = crate::recipes::add_up(&part_recipes);
        Ok(())
    }

    /// Every star chart mission (not events or Conclave), with its enemy levels from
    /// the recipes' copy of DE's `ExportRegions` (none before they're downloaded).
    async fn star_chart_missions(&self, recipes: Option<&Recipes>) -> Result<Vec<PlanetMission>> {
        let levels: HashMap<(&str, &str), EnemyLevels> = recipes
            .iter()
            .flat_map(|r| &r.node_levels)
            .map(|n| ((n.planet.as_str(), n.node.as_str()), n.levels))
            .collect();
        let rows = self.db.star_chart_missions().await?;
        Ok(rows
            .into_iter()
            .map(|(planet, node, game_mode)| {
                // "Naeglar (Caches)" is Naeglar's caches, at Naeglar's levels.
                let levels = levels
                    .get(&(planet.as_str(), node_without_suffix(&node)))
                    .copied();
                PlanetMission {
                    planet,
                    node,
                    game_mode,
                    levels,
                }
            })
            .collect())
    }

    async fn cached_recipes(&self) -> Result<Option<Recipes>> {
        Ok(self
            .db
            .meta(RECIPES_KEY)
            .await?
            .and_then(|json| serde_json::from_str(&json).ok()))
    }

    /// Download the crafting recipes (with the resource list and mission levels that go
    /// with them, see [`Recipes`]) if the saved ones are missing or over a week old.
    /// Returns whether new ones were saved. Needs the drop data, because only recipes of
    /// items that relics contain are kept.
    pub async fn refresh_recipes(&self) -> Result<bool> {
        let cached = self.cached_recipes().await?;
        let now = Timestamp::now();
        // Recipes saved by an older version lack something: get new ones.
        let fresh = cached.is_some_and(|c| {
            now.duration_since(c.fetched) < RECIPES_MAX_AGE && c.format == crate::recipes::FORMAT
        });
        if fresh {
            return Ok(false);
        }
        let relic_items = self.db.relic_reward_items().await?;
        anyhow::ensure!(
            !relic_items.is_empty(),
            "the drop data isn't downloaded yet, so recipes can't be matched to items"
        );

        let export = &self.public_export;
        let index = export.index().await?;
        let resources_json = export.file(&index, "ExportResources_en.json").await?;
        let resource_items = items_from_export(&resources_json, "ExportResources")?;
        let warframes_json = export.file(&index, "ExportWarframes_en.json").await?;
        let warframe_items = items_from_export(&warframes_json, "ExportWarframes")?;
        let weapons_json = export.file(&index, "ExportWeapons_en.json").await?;
        let weapon_items = items_from_export(&weapons_json, "ExportWeapons")?;
        // Internal name -> in-game name, for all three files.
        let names: HashMap<String, String> = resource_items
            .iter()
            .chain(&warframe_items)
            .chain(&weapon_items)
            .map(|item| (item.unique_name.clone(), item.name.clone()))
            .collect();

        let non_primes = crate::recipes::non_primes(&warframe_items, &weapon_items, &relic_items);
        let recipes_json = export.file(&index, "ExportRecipes_en.json").await?;
        let mut recipes =
            Recipes::from_export(&recipes_json, &names, &relic_items, &non_primes, now)?;
        recipes.weapons = prime_weapons(&weapon_items, &relic_items);

        // Which of the names the Wiki might list are really resources, and their
        // descriptions. Some names appear more than once; the first description wins.
        let candidates = self.resource_candidates(Some(&recipes)).await?;
        for item in resource_items {
            if !candidates.contains(&item.name) {
                continue;
            }
            let description = recipes.resources.entry(item.name).or_default();
            if description.is_empty() {
                *description = item.description.unwrap_or_default();
            }
        }
        let regions_json = export.file(&index, "ExportRegions_en.json").await?;
        recipes.node_levels = node_levels_from_export(&regions_json)?;
        self.db
            .set_meta(RECIPES_KEY, &serde_json::to_string(&recipes)?)
            .await?;
        Ok(true)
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
    /// in [`Self::arsenal_plan`].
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

    /// The live game state for the Game state page. Fetches it and caches it; if the API
    /// is unreachable, falls back to the cached copy (cycles and resets are worked out
    /// from it, so it stays useful).
    pub async fn world_state(&self) -> Result<WorldState> {
        let fetched = async {
            let json = self.api.world_state_json().await?;
            WorldState::parse(&json, Timestamp::now())
        }
        .await;
        match fetched {
            Ok(state) => {
                self.db
                    .set_meta(WORLD_STATE_KEY, &serde_json::to_string(&state)?)
                    .await?;
                Ok(state)
            }
            Err(e) => {
                let cached: Option<WorldState> = self
                    .db
                    .meta(WORLD_STATE_KEY)
                    .await?
                    .and_then(|json| serde_json::from_str(&json).ok());
                match cached {
                    Some(state) => {
                        tracing::warn!("game state request failed, using cache: {e:#}");
                        Ok(state)
                    }
                    None => Err(e.context("couldn't download the game state")),
                }
            }
        }
    }

    // ---- Item pictures ----

    /// Which picture belongs to which Prime, part and resource. Downloaded at most once a week
    /// and kept in the database; when offline, the kept copy is used. `None` if it has
    /// never been downloaded and can't be now.
    pub async fn item_images(&self) -> Result<Option<ItemImages>> {
        let cached: Option<ItemImages> = self
            .db
            .meta(ITEM_IMAGES_KEY)
            .await?
            .and_then(|json| serde_json::from_str(&json).ok());
        let now = Timestamp::now();
        // Lists saved by an older version lack something (resource icons, weapon or
        // non-Prime pictures, Market prices): get a new one.
        let fresh = cached.as_ref().is_some_and(|c| {
            now.duration_since(c.fetched) < ITEM_IMAGES_MAX_AGE
                && c.format == crate::images::FORMAT
                && !c.resources.is_empty()
                && !c.weapons.is_empty()
        });
        if fresh {
            return Ok(cached);
        }
        let fetched = async {
            let mut images = ItemImages::parse(&self.api.warframes_json().await?, now)?;
            images.add_items(&self.api.items_json().await?)?;
            anyhow::Ok(images)
        };
        match fetched.await {
            Ok(images) => {
                self.db
                    .set_meta(ITEM_IMAGES_KEY, &serde_json::to_string(&images)?)
                    .await?;
                Ok(Some(images))
            }
            Err(e) => {
                tracing::warn!("couldn't download the item picture list, using cache: {e:#}");
                Ok(cached)
            }
        }
    }

    /// The PNG bytes of an item picture, e.g. "VoltPrime.png": from the data folder, or
    /// downloaded (and kept there) the first time.
    pub async fn image_png(&self, name: &str) -> Result<Vec<u8>> {
        anyhow::ensure!(
            crate::images::is_safe_image_name(name),
            "unexpected image name `{name}`"
        );
        let path = self.images_dir.join(name);
        if let Ok(bytes) = tokio::fs::read(&path).await {
            return Ok(bytes);
        }
        let bytes = self.api.image(name).await?;
        anyhow::ensure!(
            bytes.starts_with(PNG_SIGNATURE),
            "`{name}` isn't a PNG image"
        );
        // Write to a temporary file first, so a crash can't leave half a picture behind.
        tokio::fs::create_dir_all(&self.images_dir).await?;
        let partial = path.with_extension("png.part");
        tokio::fs::write(&partial, &bytes).await?;
        tokio::fs::rename(&partial, &path).await?;
        Ok(bytes)
    }

    async fn fetch_resurgence(&self, cached: Option<&Resurgence>) -> Result<Resurgence> {
        let warframes: Vec<String> = self
            .primes()
            .await?
            .into_iter()
            .filter(|(_, kind)| *kind == ArsenalKind::Warframe)
            .map(|(name, _)| name)
            .collect();
        let weapon_names: HashMap<String, String> = self
            .cached_recipes()
            .await?
            .into_iter()
            .flat_map(|r| r.weapons)
            .map(|w| (w.unique_name, w.name))
            .collect();
        let json = self.api.vault_trader().await?;
        let mut r = crate::resurgence::parse(&json, &warframes, &weapon_names)?;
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
        let rows = self.db.preference_rows().await?;
        let prefs = preference_rows::from_rows(&rows);
        // A new install, an option added by an update, or rows an older version wrote:
        // write every option out as its own row, and delete the old rows.
        if preference_rows::needs_rewrite(&rows) {
            self.set_preferences(&prefs).await?;
            for key in preference_rows::obsolete_row_keys() {
                if rows.contains_key(key) {
                    self.db.delete_preference_row(key).await?;
                }
            }
        }
        Ok(prefs)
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

    /// Save `prefs`: a row for every option.
    pub async fn set_preferences(&self, prefs: &Preferences) -> Result<()> {
        self.db
            .write_preference_rows(&preference_rows::to_rows(prefs))
            .await
    }

    // ---- Reward boards ----

    /// What the Holdfasts', Cavia's, the Hex's and Fornax's bounties can reward, from the
    /// stored drop tables (see [`crate::reward_boards`]).
    pub async fn reward_boards(&self) -> Result<Vec<RewardBoard>> {
        let bounty_rewards = self.db.bounty_rewards().await?;
        let fornax = self
            .db
            .planet_missions(reward_boards::FORNAX_PLANET)
            .await?;
        Ok(reward_boards::boards(&bounty_rewards, &fornax))
    }

    // ---- Section states ----

    /// Expandable sections the user opened or closed: section key -> open.
    pub async fn section_states(&self) -> Result<BTreeMap<String, bool>> {
        self.db.section_states().await
    }

    /// Save a section as open or closed, or with `None` forget it.
    pub async fn set_section_state(&self, key: &str, open: Option<bool>) -> Result<()> {
        self.db.set_section_state(key, open).await
    }

    pub async fn clear_section_states(&self) -> Result<()> {
        self.db.clear_section_states().await
    }
}

/// The Prime weapons that relics hold parts of (their blueprint is a relic item), with
/// their Arsenal tab. Weapons of other kinds (arch-guns, sentinel weapons, ...) are left
/// out.
fn prime_weapons(
    weapon_items: &[crate::recipes::ExportItem],
    relic_items: &HashSet<String>,
) -> Vec<PrimeWeapon> {
    let mut weapons: Vec<PrimeWeapon> = Vec::new();
    for item in weapon_items {
        let Some(kind) = item.product_category.as_deref().and_then(weapon_kind) else {
            continue;
        };
        let from_relics = relic_items.contains(&format!("{} Blueprint", item.name));
        let seen = weapons.iter().any(|w| w.name == item.name);
        if item.name.ends_with(" Prime") && from_relics && !seen {
            weapons.push(PrimeWeapon {
                name: item.name.clone(),
                kind,
                unique_name: item.unique_name.clone(),
            });
        }
    }
    weapons
}
