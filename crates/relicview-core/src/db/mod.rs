//! Local SQLite storage. The pool is cheap to clone and safe to share across tasks.

use std::collections::{BTreeMap, HashSet};

use crate::railjack::{RAILJACK_GAME_MODE, RailjackNodes};
use crate::resources::{EnemyRow, RewardRow};
use std::path::Path;
use std::str::FromStr;

use anyhow::Result;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};

use crate::config::DbConfig;
use crate::models::{
    BountyReward, DataInfo, DropData, DropEntry, DropSource, MissionNode, MissionReward,
    OtherDropKind,
};
use crate::non_primes::DropRow;

/// A part inside a relic, at one refinement.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct RelicRewardRow {
    pub relic: String,
    pub refinement: String,
    pub item: String,
    pub rarity: String,
    pub chance: f64,
}

/// A (non-event) mission reward table that drops a relic.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct RelicSourceRow {
    pub relic: String,
    pub planet: String,
    pub node: String,
    pub game_mode: String,
    pub rotation: Option<String>,
    pub chance: f64,
}

#[derive(Clone)]
pub struct Database {
    pool: SqlitePool,
}

/// Bring the database up to date. The migrations are embedded into the binary at compile
/// time.
///
/// Migrations a newer version of RelicView has applied, which this one doesn't know, are
/// skipped instead of refusing to open the database, so going back a version keeps
/// working. That only holds while migrations are additive: they may add tables and
/// columns, but must not rename or remove anything an older version reads.
async fn run_migrations(pool: &SqlitePool) -> Result<()> {
    let mut migrator = sqlx::migrate!("./migrations");
    migrator.set_ignore_missing(true);
    migrator.run(pool).await?;
    Ok(())
}

impl Database {
    /// Open (creating if needed) the database file in `data_dir` and apply pending migrations.
    pub async fn open(data_dir: &Path, cfg: &DbConfig) -> Result<Self> {
        let path = data_dir.join(&cfg.file_name);
        tracing::info!("database: {}", path.display());
        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
            .create_if_missing(true)
            // WAL lets reads run while a write is in progress.
            .journal_mode(SqliteJournalMode::Wal);
        Self::connect(options, cfg.max_connections).await
    }

    /// In-memory database, for tests. One connection only: each SQLite connection
    /// to `:memory:` would otherwise get its own separate, empty database.
    #[cfg(test)]
    pub async fn in_memory() -> Result<Self> {
        Self::connect(SqliteConnectOptions::from_str("sqlite::memory:")?, 1).await
    }

    async fn connect(options: SqliteConnectOptions, max_connections: u32) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(max_connections)
            .connect_with(options)
            .await?;
        run_migrations(&pool).await?;
        Ok(Self { pool })
    }

    /// Insert or update drop rows in a single transaction.
    pub async fn upsert_drops(&self, drops: &[DropEntry]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for d in drops {
            sqlx::query(
                "INSERT INTO drops (place, item, rarity, chance)
                 VALUES (?, ?, ?, ?)
                 ON CONFLICT (place, item, rarity)
                 DO UPDATE SET chance = excluded.chance, fetched_at = unixepoch()",
            )
            .bind(&d.place)
            .bind(&d.item)
            .bind(&d.rarity)
            .bind(d.chance)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Cached rows whose place or item contains `query` (case-insensitive).
    pub async fn search_drops(&self, query: &str) -> Result<Vec<DropEntry>> {
        let pattern = format!("%{query}%");
        // The search API has the same unreliable relic rarity labels as the drop data
        // (see `crate::rarity`), so relic rows take their rarity from the relic tables,
        // which were fixed on import. A relic place is "Axi A6 Relic" or
        // "Axi A6 Relic (Radiant)"; `relic_name` strips the refinement to match
        // `relics.full_name`.
        let rows = sqlx::query_as::<_, DropEntry>(
            "WITH found AS (
                 SELECT place, item, rarity, chance,
                        CASE WHEN instr(place, ' (') > 0
                             THEN substr(place, 1, instr(place, ' (') - 1)
                             ELSE place END AS relic_name
                 FROM drops
                 WHERE place LIKE ?1 OR item LIKE ?1
             )
             SELECT found.place, found.item,
                    COALESCE(fixed.rarity, found.rarity) AS rarity,
                    found.chance
             FROM found
             LEFT JOIN relics ON relics.full_name = found.relic_name
             LEFT JOIN relic_rewards AS fixed
                    ON fixed.relic_id = relics.id
                   AND fixed.item = found.item
                   AND fixed.refinement = 'Intact'
             ORDER BY found.place, found.chance DESC",
        )
        .bind(pattern)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }
}

// ---- Drop-table dump ----

impl Database {
    /// Replace all drop-table data in one transaction, so readers never see half of it.
    pub async fn replace_drop_data(&self, data: &DropData) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for sql in [
            "DELETE FROM mission_rewards",
            "DELETE FROM missions",
            "DELETE FROM relic_rewards",
            "DELETE FROM relics",
            "DELETE FROM enemy_resource_drops",
            "DELETE FROM bounty_rewards",
            "DELETE FROM other_drops",
        ] {
            sqlx::query(sql).execute(&mut *tx).await?;
        }

        for m in &data.missions {
            let (id,): (i64,) = sqlx::query_as(
                "INSERT INTO missions (planet, node, game_mode, is_event) VALUES (?, ?, ?, ?)
                 RETURNING id",
            )
            .bind(&m.planet)
            .bind(&m.node)
            .bind(&m.game_mode)
            .bind(m.is_event)
            .fetch_one(&mut *tx)
            .await?;
            for r in &m.rewards {
                sqlx::query(
                    "INSERT INTO mission_rewards (mission_id, rotation, item, rarity, chance)
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(id)
                .bind(&r.rotation)
                .bind(&r.item)
                .bind(&r.rarity)
                .bind(r.chance)
                .execute(&mut *tx)
                .await?;
            }
        }

        for t in &data.relics {
            let (id,): (i64,) = sqlx::query_as(
                "INSERT INTO relics (full_name, tier, name) VALUES (?, ?, ?)
                 ON CONFLICT (full_name) DO UPDATE SET tier = excluded.tier
                 RETURNING id",
            )
            .bind(t.full_name())
            .bind(&t.tier)
            .bind(&t.name)
            .fetch_one(&mut *tx)
            .await?;
            for r in &t.rewards {
                sqlx::query(
                    "INSERT INTO relic_rewards (relic_id, refinement, item, rarity, chance)
                     VALUES (?, ?, ?, ?, ?)
                     ON CONFLICT DO UPDATE SET chance = excluded.chance",
                )
                .bind(id)
                .bind(&t.refinement)
                .bind(&r.item)
                .bind(&r.rarity)
                .bind(r.chance)
                .execute(&mut *tx)
                .await?;
            }
        }

        for d in &data.enemy_resources {
            sqlx::query(
                "INSERT INTO enemy_resource_drops (enemy, resource, chance) VALUES (?, ?, ?)",
            )
            .bind(&d.enemy)
            .bind(&d.resource)
            .bind(d.chance)
            .execute(&mut *tx)
            .await?;
        }

        for b in &data.bounty_rewards {
            sqlx::query(
                "INSERT INTO bounty_rewards (source, level, rotation, stage, item, rarity, chance)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&b.table)
            .bind(&b.level)
            .bind(&b.rotation)
            .bind(&b.stage)
            .bind(&b.item)
            .bind(&b.rarity)
            .bind(b.chance)
            .execute(&mut *tx)
            .await?;
        }

        for d in &data.other_drops {
            sqlx::query(
                "INSERT INTO other_drops (kind, source, rotation, item, rarity, chance)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(d.kind.as_str())
            .bind(&d.source)
            .bind(&d.rotation)
            .bind(&d.item)
            .bind(&d.rarity)
            .bind(d.chance)
            .execute(&mut *tx)
            .await?;
        }

        if let Some(info) = &data.info {
            sqlx::query("INSERT OR REPLACE INTO meta (key, value) VALUES ('data_info', ?)")
                .bind(serde_json::to_string(info)?)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Generic cached values (e.g. the last Prime Resurgence response).
    pub async fn meta(&self, key: &str) -> Result<Option<String>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT value FROM meta WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|(v,)| v))
    }

    pub async fn delete_meta(&self, key: &str) -> Result<()> {
        sqlx::query("DELETE FROM meta WHERE key = ?")
            .bind(key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        sqlx::query("INSERT OR REPLACE INTO meta (key, value) VALUES (?, ?)")
            .bind(key)
            .bind(value)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// A cached value saved with [`Self::set_meta_json`]. `None` if there's none, or if it
    /// can't be read (e.g. saved by a version that stored something else there).
    pub async fn meta_json<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        Ok(self
            .meta(key)
            .await?
            .and_then(|json| serde_json::from_str(&json).ok()))
    }

    /// Save `value` as JSON, to read back with [`Self::meta_json`].
    pub async fn set_meta_json<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.set_meta(key, &serde_json::to_string(value)?).await
    }

    /// Version of the imported dump, if any has been imported.
    pub async fn data_info(&self) -> Result<Option<DataInfo>> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT value FROM meta WHERE key = 'data_info'")
                .fetch_optional(&self.pool)
                .await?;
        Ok(row.map(|(v,)| serde_json::from_str(&v)).transpose()?)
    }

    /// Distinct relic reward item names matching a SQL LIKE pattern.
    pub async fn relic_items_like(&self, pattern: &str) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT DISTINCT item FROM relic_rewards WHERE item LIKE ? ORDER BY item",
        )
        .bind(pattern)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(s,)| s).collect())
    }

    /// The Railjack nodes of the imported drop tables (see [`RailjackNodes`]).
    pub async fn railjack_nodes(&self) -> Result<RailjackNodes> {
        let nodes: Vec<String> =
            sqlx::query_scalar("SELECT node FROM missions WHERE game_mode = ?")
                .bind(RAILJACK_GAME_MODE)
                .fetch_all(&self.pool)
                .await?;
        Ok(RailjackNodes::from_missions(
            nodes.iter().map(|node| (node.as_str(), RAILJACK_GAME_MODE)),
        ))
    }

    /// Every star chart mission as (planet, node, mission type), e.g. ("Void", "Ani",
    /// "Survival"). Event and Conclave (player-versus-player) missions are left out.
    pub async fn star_chart_missions(&self) -> Result<Vec<(String, String, String)>> {
        Ok(sqlx::query_as(
            "SELECT planet, node, game_mode FROM missions
             WHERE is_event = 0 AND game_mode <> 'Conclave'
             ORDER BY planet, node",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Relics that a non-event mission on `planet` drops, e.g. "Lith V20 Relic".
    pub async fn relics_dropped_on_planet(&self, planet: &str) -> Result<HashSet<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT DISTINCT mr.item
             FROM mission_rewards mr JOIN missions m ON m.id = mr.mission_id
             WHERE m.planet = ? AND NOT m.is_event AND mr.item LIKE '% Relic'",
        )
        .bind(planet)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(relic,)| relic).collect())
    }

    /// Every relic with its tier and whether any non-event mission drops it.
    pub async fn relic_list(&self) -> Result<Vec<(String, String, bool)>> {
        Ok(sqlx::query_as(
            "SELECT r.full_name, r.tier, NOT EXISTS (
                 SELECT 1 FROM mission_rewards mr JOIN missions m ON m.id = mr.mission_id
                 WHERE mr.item = r.full_name AND m.is_event = 0
             ) AS vaulted
             FROM relics r",
        )
        .fetch_all(&self.pool)
        .await?)
    }

    /// Contents of one relic at every refinement.
    pub async fn relic_contents(&self, relic: &str) -> Result<Vec<RelicRewardRow>> {
        Ok(sqlx::query_as(
            "SELECT r.full_name AS relic, rr.refinement, rr.item, rr.rarity, rr.chance
             FROM relic_rewards rr JOIN relics r ON r.id = rr.relic_id
             WHERE r.full_name = ?",
        )
        .bind(relic)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Every relic (at every refinement) containing any of `items`.
    pub async fn relic_rewards_for_items(&self, items: &[String]) -> Result<Vec<RelicRewardRow>> {
        // json_each turns a JSON array into rows: an IN-list of any length with one bind.
        Ok(sqlx::query_as(
            "SELECT r.full_name AS relic, rr.refinement, rr.item, rr.rarity, rr.chance
             FROM relic_rewards rr JOIN relics r ON r.id = rr.relic_id
             WHERE rr.item IN (SELECT value FROM json_each(?))",
        )
        .bind(serde_json::to_string(items)?)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Non-event missions that drop any of `relics`.
    pub async fn relic_sources(&self, relics: &[String]) -> Result<Vec<RelicSourceRow>> {
        Ok(sqlx::query_as(
            "SELECT mr.item AS relic, m.planet, m.node, m.game_mode, mr.rotation, mr.chance
             FROM mission_rewards mr JOIN missions m ON m.id = mr.mission_id
             WHERE m.is_event = 0 AND mr.item IN (SELECT value FROM json_each(?))",
        )
        .bind(serde_json::to_string(relics)?)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Mission rewards that may be one of `resources`, in any stack size ("Neurodes",
    /// "2X Neurodes"). Event and Conclave (player-versus-player) missions are left out.
    /// May include a few other items; [`crate::resources::farm`] picks the right ones.
    pub async fn resource_rewards(&self, resources: &[String]) -> Result<Vec<RewardRow>> {
        Ok(sqlx::query_as(
            "SELECT mr.item, m.planet, m.node, m.game_mode, mr.rotation, mr.chance
             FROM mission_rewards mr JOIN missions m ON m.id = mr.mission_id
             WHERE m.is_event = 0 AND m.game_mode <> 'Conclave'
               AND (mr.item IN (SELECT value FROM json_each(?1))
                    -- '2X Neurodes': the name after the count
                    OR substr(mr.item, instr(mr.item, 'X ') + 2)
                       IN (SELECT value FROM json_each(?1)))",
        )
        .bind(serde_json::to_string(resources)?)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Enemies that drop one of `resources` themselves.
    pub async fn enemy_resource_drops(&self, resources: &[String]) -> Result<Vec<EnemyRow>> {
        Ok(sqlx::query_as(
            "SELECT enemy, resource AS item, chance FROM enemy_resource_drops
             WHERE resource IN (SELECT value FROM json_each(?))",
        )
        .bind(serde_json::to_string(resources)?)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Every resource an enemy drops, by name.
    pub async fn enemy_resource_names(&self) -> Result<Vec<String>> {
        Ok(
            sqlx::query_scalar("SELECT DISTINCT resource FROM enemy_resource_drops ORDER BY 1")
                .fetch_all(&self.pool)
                .await?,
        )
    }

    /// Every item a relic can contain, e.g. "Volt Prime Neuroptics Blueprint".
    pub async fn relic_reward_items(&self) -> Result<HashSet<String>> {
        let items: Vec<String> = sqlx::query_scalar("SELECT DISTINCT item FROM relic_rewards")
            .fetch_all(&self.pool)
            .await?;
        Ok(items.into_iter().collect())
    }

    /// Every item that a star chart mission, bounty or other reward ([`OtherDropKind`])
    /// can be, lowercased: whatever relics aren't the only source of. Event and Conclave
    /// missions are left out.
    pub async fn dropped_items(&self) -> Result<HashSet<String>> {
        let items: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT lower(mr.item)
             FROM mission_rewards mr JOIN missions m ON m.id = mr.mission_id
             WHERE m.is_event = 0 AND m.game_mode <> 'Conclave'
             UNION SELECT lower(item) FROM bounty_rewards
             UNION SELECT lower(item) FROM other_drops",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(items.into_iter().collect())
    }

    /// Every star chart mission reward, bounty reward and other reward that is one of
    /// `items` (lowercased: the drop tables capitalize some names differently from DE's
    /// export). Event and Conclave missions are left out.
    pub async fn drop_rows(&self, items: &[String]) -> Result<Vec<DropRow>> {
        let wanted = serde_json::to_string(items)?;
        let missions: Vec<MissionDropRow> = sqlx::query_as(
            "SELECT mr.item, m.planet, m.node, m.game_mode, mr.rotation, mr.chance
             FROM mission_rewards mr JOIN missions m ON m.id = mr.mission_id
             WHERE m.is_event = 0 AND m.game_mode <> 'Conclave'
               AND lower(mr.item) IN (SELECT value FROM json_each(?))
             ORDER BY m.planet, m.node",
        )
        .bind(&wanted)
        .fetch_all(&self.pool)
        .await?;
        let bounties: Vec<BountyDropRow> = sqlx::query_as(
            "SELECT item, level, rotation, stage, chance FROM bounty_rewards
             WHERE lower(item) IN (SELECT value FROM json_each(?)) ORDER BY rowid",
        )
        .bind(&wanted)
        .fetch_all(&self.pool)
        .await?;
        let others: Vec<OtherDropRow> = sqlx::query_as(
            "SELECT item, kind, source, rotation, chance FROM other_drops
             WHERE lower(item) IN (SELECT value FROM json_each(?)) ORDER BY rowid",
        )
        .bind(&wanted)
        .fetch_all(&self.pool)
        .await?;

        let mut rows = Vec::new();
        for row in missions {
            let source = DropSource::Mission {
                planet: row.planet,
                node: row.node,
                game_mode: row.game_mode,
                rotation: row.rotation,
            };
            rows.push(DropRow {
                item: row.item,
                source,
                chance: row.chance,
            });
        }
        for row in bounties {
            // The drop tables write some levels with two spaces ("Level  50 - 55").
            let bounty = row.level.split_whitespace().collect::<Vec<_>>().join(" ");
            let source = DropSource::Bounty {
                bounty,
                rotation: row.rotation,
                stage: row.stage,
            };
            rows.push(DropRow {
                item: row.item,
                source,
                chance: row.chance,
            });
        }
        for row in others {
            let source = match OtherDropKind::from_database(&row.kind) {
                Some(OtherDropKind::Enemy) => DropSource::Enemy { enemy: row.source },
                Some(OtherDropKind::Key) => DropSource::Key {
                    key: row.source,
                    rotation: row.rotation,
                },
                Some(OtherDropKind::Special) => DropSource::Special {
                    mission: row.source,
                    rotation: row.rotation,
                },
                Some(OtherDropKind::Sortie) => DropSource::Sortie,
                None => continue,
            };
            rows.push(DropRow {
                item: row.item,
                source,
                chance: row.chance,
            });
        }
        Ok(rows)
    }

    /// Mission types (game modes) of non-event missions that drop at least one relic.
    pub async fn relic_mission_types(&self) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT DISTINCT m.game_mode FROM missions m
             JOIN mission_rewards mr ON mr.mission_id = m.id
             WHERE m.is_event = 0 AND mr.item LIKE '% Relic'
             ORDER BY m.game_mode",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(s,)| s).collect())
    }
}

// ---- Reward boards (see `crate::reward_boards`) ----

// ---- Drops of non-Prime parts (see `Database::drop_rows`) ----

/// A star chart mission reward, as [`Database::drop_rows`] reads it.
#[derive(sqlx::FromRow)]
struct MissionDropRow {
    item: String,
    planet: String,
    node: String,
    game_mode: String,
    rotation: Option<String>,
    chance: f64,
}

/// A bounty reward, as [`Database::drop_rows`] reads it.
#[derive(sqlx::FromRow)]
struct BountyDropRow {
    item: String,
    level: String,
    rotation: Option<String>,
    stage: Option<String>,
    chance: f64,
}

/// A row of `other_drops`, as [`Database::drop_rows`] reads it.
#[derive(sqlx::FromRow)]
struct OtherDropRow {
    item: String,
    kind: String,
    source: String,
    rotation: Option<String>,
    chance: f64,
}

/// A row of `bounty_rewards`.
#[derive(sqlx::FromRow)]
struct BountyRewardRow {
    source: String,
    level: String,
    rotation: Option<String>,
    stage: Option<String>,
    item: String,
    rarity: String,
    chance: f64,
}

/// One reward of one mission, as [`Database::planet_missions`] reads it.
#[derive(sqlx::FromRow)]
struct PlanetMissionRewardRow {
    node: String,
    game_mode: String,
    is_event: bool,
    rotation: Option<String>,
    item: String,
    rarity: String,
    chance: f64,
}

impl Database {
    /// Every stored bounty reward, in import order.
    pub async fn bounty_rewards(&self) -> Result<Vec<BountyReward>> {
        let rows: Vec<BountyRewardRow> = sqlx::query_as(
            "SELECT source, level, rotation, stage, item, rarity, chance
             FROM bounty_rewards ORDER BY rowid",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| BountyReward {
                table: row.source,
                level: row.level,
                rotation: row.rotation,
                stage: row.stage,
                item: row.item,
                rarity: row.rarity,
                chance: row.chance,
            })
            .collect())
    }

    /// Every mission on `planet` (e.g. "Fornax") with its rewards, in import order.
    pub async fn planet_missions(&self, planet: &str) -> Result<Vec<MissionNode>> {
        let rows: Vec<PlanetMissionRewardRow> = sqlx::query_as(
            "SELECT m.node, m.game_mode, m.is_event, r.rotation, r.item, r.rarity, r.chance
             FROM missions m JOIN mission_rewards r ON r.mission_id = m.id
             WHERE m.planet = ? ORDER BY m.id, r.rowid",
        )
        .bind(planet)
        .fetch_all(&self.pool)
        .await?;
        let mut missions: Vec<MissionNode> = Vec::new();
        for row in rows {
            if missions.last().is_none_or(|m| m.node != row.node) {
                missions.push(MissionNode {
                    planet: planet.to_owned(),
                    node: row.node,
                    game_mode: row.game_mode,
                    is_event: row.is_event,
                    rewards: Vec::new(),
                });
            }
            let mission = missions.last_mut().expect("a mission was just added");
            mission.rewards.push(MissionReward {
                rotation: row.rotation,
                item: row.item,
                rarity: row.rarity,
                chance: row.chance,
            });
        }
        Ok(missions)
    }
}

// ---- Preferences ----
//
// One row per option; see `crate::preference_rows`.

impl Database {
    /// Every saved preference row: option key -> JSON value.
    pub async fn preference_rows(&self) -> Result<BTreeMap<String, String>> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM preferences")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().collect())
    }

    /// Write `rows` (option key -> JSON value) in one transaction. Other rows are kept,
    /// e.g. options from a newer version.
    pub async fn write_preference_rows(&self, rows: &BTreeMap<String, String>) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for (key, value) in rows {
            sqlx::query("INSERT OR REPLACE INTO preferences (key, value) VALUES (?, ?)")
                .bind(key)
                .bind(value)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Delete one preference row, e.g. the old single row once it's been split up.
    pub async fn delete_preference_row(&self, key: &str) -> Result<()> {
        sqlx::query("DELETE FROM preferences WHERE key = ?")
            .bind(key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

// ---- Section states ----

impl Database {
    /// Every saved section state: section key -> open.
    pub async fn section_states(&self) -> Result<BTreeMap<String, bool>> {
        let rows: Vec<(String, bool)> = sqlx::query_as("SELECT key, open FROM section_states")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().collect())
    }

    /// Save a section as open or closed, or with `None` forget it (it's back to how it
    /// starts).
    pub async fn set_section_state(&self, key: &str, open: Option<bool>) -> Result<()> {
        match open {
            Some(open) => {
                sqlx::query("INSERT OR REPLACE INTO section_states (key, open) VALUES (?, ?)")
                    .bind(key)
                    .bind(open)
                    .execute(&self.pool)
                    .await?;
            }
            None => {
                sqlx::query("DELETE FROM section_states WHERE key = ?")
                    .bind(key)
                    .execute(&self.pool)
                    .await?;
            }
        }
        Ok(())
    }

    /// Forget every section state.
    pub async fn clear_section_states(&self) -> Result<()> {
        sqlx::query("DELETE FROM section_states")
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrations_from_a_newer_version_are_skipped() {
        let db = Database::in_memory().await.unwrap();
        // What a later version of RelicView would leave behind after its own migration.
        sqlx::query(
            "INSERT INTO _sqlx_migrations \
             (version, description, success, checksum, execution_time) \
             VALUES (29991231000000, 'from a newer version', TRUE, X'00', 0)",
        )
        .execute(&db.pool)
        .await
        .unwrap();
        run_migrations(&db.pool)
            .await
            .expect("an older version still opens the database");
    }

    #[tokio::test]
    async fn upsert_then_search() -> Result<()> {
        let db = Database::in_memory().await?;
        let drop = DropEntry {
            place: "Axi A6 Relic".into(),
            item: "Zhuge Prime Blueprint".into(),
            rarity: Some("Uncommon".into()),
            chance: 11.0,
        };
        db.upsert_drops(std::slice::from_ref(&drop)).await?;
        db.upsert_drops(&[drop]).await?; // second insert updates, doesn't duplicate

        let found = db.search_drops("axi a6").await?;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].item, "Zhuge Prime Blueprint");
        Ok(())
    }

    #[tokio::test]
    async fn import_and_query_drop_data() -> Result<()> {
        use crate::models::*;
        let db = Database::in_memory().await?;
        let data = DropData {
            info: Some(DataInfo {
                hash: "h1".into(),
                modified: 1,
            }),
            missions: vec![
                MissionNode {
                    planet: "Void".into(),
                    node: "Hepit".into(),
                    game_mode: "Capture".into(),
                    is_event: false,
                    rewards: vec![MissionReward {
                        rotation: None,
                        item: "Axi A6 Relic".into(),
                        rarity: "Rare".into(),
                        chance: 6.67,
                    }],
                },
                MissionNode {
                    planet: "Earth".into(),
                    node: "Event Node".into(),
                    game_mode: "Defense".into(),
                    is_event: true,
                    rewards: vec![MissionReward {
                        rotation: Some("A".into()),
                        item: "Axi A6 Relic".into(),
                        rarity: "Rare".into(),
                        chance: 50.0,
                    }],
                },
            ],
            relics: vec![RelicTable {
                tier: "Axi".into(),
                name: "A6".into(),
                refinement: "Intact".into(),
                rewards: vec![RelicReward {
                    item: "Atlas Prime Neuroptics Blueprint".into(),
                    rarity: "Rare".into(),
                    chance: 2.0,
                }],
            }],
            enemy_resources: vec![EnemyResourceDrop {
                enemy: "Raptor".into(),
                resource: "Neural Sensors".into(),
                chance: 50.0,
            }],
            bounty_rewards: vec![BountyReward {
                table: "zarimanRewards".into(),
                level: "Level  50 - 55 Zariman Bounty".into(),
                rotation: Some("C".into()),
                stage: Some("Final stage".into()),
                item: "500 Endo".into(),
                rarity: "Uncommon".into(),
                chance: 17.39,
            }],
            other_drops: vec![OtherDrop {
                kind: OtherDropKind::Enemy,
                source: "Exploiter Orb".into(),
                rotation: None,
                item: "Hildryn Neuroptics Blueprint".into(),
                rarity: "Uncommon".into(),
                chance: 38.72,
            }],
        };
        db.replace_drop_data(&data).await?;
        db.replace_drop_data(&data).await?; // replacing again must not duplicate

        assert_eq!(db.data_info().await?.unwrap().hash, "h1");
        let rows = db
            .relic_rewards_for_items(&["Atlas Prime Neuroptics Blueprint".into()])
            .await?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].relic, "Axi A6 Relic");
        let sources = db.relic_sources(&["Axi A6 Relic".into()]).await?;
        assert_eq!(sources.len(), 1, "event missions are excluded");
        assert_eq!(sources[0].node, "Hepit");
        assert_eq!(db.relic_mission_types().await?, vec!["Capture".to_string()]);
        let enemies = db.enemy_resource_drops(&["Neural Sensors".into()]).await?;
        assert_eq!(
            enemies.len(),
            1,
            "replacing again must not duplicate enemy drops"
        );
        assert_eq!(enemies[0].enemy, "Raptor");
        assert_eq!(db.bounty_rewards().await?, data.bounty_rewards);
        let void = db.planet_missions("Void").await?;
        assert_eq!(void.len(), 1);
        assert_eq!(void[0].rewards[0].item, "Axi A6 Relic");

        let dropped = db.dropped_items().await?;
        for item in ["axi a6 relic", "500 endo", "hildryn neuroptics blueprint"] {
            assert!(dropped.contains(item), "{item} is listed");
        }
        let wanted = [
            "hildryn neuroptics blueprint".to_owned(),
            "500 endo".to_owned(),
        ];
        let rows = db.drop_rows(&wanted).await?;
        let sources: Vec<&DropSource> = rows.iter().map(|r| &r.source).collect();
        assert_eq!(
            sources,
            [
                &DropSource::Bounty {
                    bounty: "Level 50 - 55 Zariman Bounty".into(),
                    rotation: Some("C".into()),
                    stage: Some("Final stage".into()),
                },
                &DropSource::Enemy {
                    enemy: "Exploiter Orb".into()
                },
            ],
            "one row each, the bounty level's double space tidied"
        );
        Ok(())
    }

    #[tokio::test]
    async fn preference_rows_round_trip() -> Result<()> {
        let db = Database::in_memory().await?;
        assert!(db.preference_rows().await?.is_empty());
        let rows = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        db.write_preference_rows(&rows(&[("a", "1"), ("b", "2")]))
            .await?;
        db.write_preference_rows(&rows(&[("a", "3")])).await?;
        assert_eq!(db.preference_rows().await?, rows(&[("a", "3"), ("b", "2")]));
        Ok(())
    }

    /// What `RelicService::preferences` does with a pre-0.4 save: read the single row,
    /// write a row for every option, delete the single row.
    #[tokio::test]
    async fn the_old_single_preferences_row_is_split_up() -> Result<()> {
        use crate::preference_rows::{self, OLD_SINGLE_ROW_KEY};
        let db = Database::in_memory().await?;
        sqlx::query("INSERT INTO preferences (key, value) VALUES (?, ?)")
            .bind(OLD_SINGLE_ROW_KEY)
            .bind(r#"{"light_mode":true,"sidebar_collapsed":false,"chances":{"squad_size":1}}"#)
            .execute(&db.pool)
            .await?;
        let prefs = preference_rows::from_rows(&db.preference_rows().await?);
        db.write_preference_rows(&preference_rows::to_rows(&prefs))
            .await?;
        db.delete_preference_row(OLD_SINGLE_ROW_KEY).await?;
        let rows = db.preference_rows().await?;
        assert!(!rows.contains_key(OLD_SINGLE_ROW_KEY));
        assert!(
            !preference_rows::needs_rewrite(&rows),
            "every option has a row"
        );
        assert_eq!(rows["light_mode"], "true");
        assert_eq!(rows["chances.squad_size"], "1");
        assert_eq!(rows["chances.refinement"], "\"Intact\"");
        assert_eq!(preference_rows::from_rows(&rows), prefs);
        Ok(())
    }

    #[tokio::test]
    async fn section_states_round_trip() -> Result<()> {
        let db = Database::in_memory().await?;
        db.set_section_state("x", Some(false)).await?;
        db.set_section_state("y", Some(true)).await?;
        db.set_section_state("y", Some(false)).await?;
        db.set_section_state("x", None).await?;
        let states = db.section_states().await?;
        assert_eq!(
            states.into_iter().collect::<Vec<_>>(),
            [("y".to_owned(), false)]
        );
        db.clear_section_states().await?;
        assert!(db.section_states().await?.is_empty());
        Ok(())
    }
}
