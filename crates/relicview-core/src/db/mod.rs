//! Local SQLite storage. The pool is cheap to clone and safe to share across tasks.

use std::collections::HashSet;
use std::path::Path;
use std::str::FromStr;

use anyhow::Result;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};

use crate::config::DbConfig;
use crate::models::{DataInfo, DropData, DropEntry};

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
        // Migrations are embedded into the binary at compile time.
        sqlx::migrate!("./migrations").run(&pool).await?;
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

// ---- Preferences ----

impl Database {
    pub async fn preference(&self, key: &str) -> Result<Option<String>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT value FROM preferences WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|(v,)| v))
    }

    pub async fn set_preference(&self, key: &str, value: &str) -> Result<()> {
        sqlx::query("INSERT OR REPLACE INTO preferences (key, value) VALUES (?, ?)")
            .bind(key)
            .bind(value)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        Ok(())
    }

    #[tokio::test]
    async fn preferences_round_trip() -> Result<()> {
        let db = Database::in_memory().await?;
        assert_eq!(db.preference("x").await?, None);
        db.set_preference("x", "1").await?;
        db.set_preference("x", "2").await?;
        assert_eq!(db.preference("x").await?.as_deref(), Some("2"));
        Ok(())
    }
}
