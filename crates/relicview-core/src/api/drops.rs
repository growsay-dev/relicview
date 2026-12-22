//! Client for the full drop-table dump at drops.warframestat.us.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use anyhow::Result;
use reqwest::Client;
use serde::Deserialize;

use crate::config::ApiConfig;
use crate::models::{DataInfo, DropData, MissionNode, MissionReward, RelicReward, RelicTable};

#[derive(Clone)]
pub struct DropDataClient {
    http: Client,
    base_url: String,
}

impl DropDataClient {
    pub fn new(cfg: &ApiConfig) -> Result<Self> {
        let http = Client::builder()
            .user_agent(concat!(
                env!("CARGO_PKG_NAME"),
                "/",
                env!("CARGO_PKG_VERSION")
            ))
            .timeout(Duration::from_secs(cfg.download_timeout_secs))
            .build()?;
        Ok(Self {
            http,
            base_url: cfg.drops_base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Small file with the dump's hash: cheap to check before downloading everything.
    pub async fn info(&self) -> Result<DataInfo> {
        let url = format!("{}/data/info.json", self.base_url);
        Ok(self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    /// Download and normalize the whole dump.
    pub async fn all(&self) -> Result<DropData> {
        let url = format!("{}/data/all.json", self.base_url);
        let bytes = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        parse_all(&bytes)
    }
}

// ---- Raw JSON shape (only the parts we use) ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAll {
    mission_rewards: BTreeMap<String, BTreeMap<String, RawNode>>,
    relics: Vec<RawRelic>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawNode {
    game_mode: String,
    #[serde(default)]
    is_event: bool,
    rewards: RawRewards,
}

/// Endless missions have rotations `{"A": [...], "B": [...]}`; others a single list.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawRewards {
    Rotations(BTreeMap<String, Vec<RawReward>>),
    Single(Vec<RawReward>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawReward {
    item_name: String,
    #[serde(default)]
    rarity: String,
    chance: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRelic {
    tier: String,
    relic_name: Option<String>,
    state: String,
    rewards: Vec<RawReward>,
}

pub fn parse_all(json: &[u8]) -> Result<DropData> {
    let raw: RawAll = serde_json::from_slice(json)?;

    let mut missions = Vec::new();
    for (planet, nodes) in raw.mission_rewards {
        for (node, n) in nodes {
            let tables: Vec<(Option<String>, Vec<RawReward>)> = match n.rewards {
                RawRewards::Rotations(map) => map.into_iter().map(|(k, v)| (Some(k), v)).collect(),
                RawRewards::Single(list) => vec![(None, list)],
            };
            let rewards = tables
                .into_iter()
                .flat_map(|(rotation, rows)| merge_rows(rotation, rows))
                .collect();
            missions.push(MissionNode {
                planet: planet.clone(),
                node,
                game_mode: n.game_mode,
                is_event: n.is_event,
                rewards,
            });
        }
    }

    let relics = raw
        .relics
        .into_iter()
        // A few entries (e.g. one Requiem table) have no relic name; skip them.
        .filter_map(|r| {
            Some(RelicTable {
                name: r.relic_name?,
                tier: r.tier,
                refinement: r.state,
                rewards: r
                    .rewards
                    .into_iter()
                    .map(|x| RelicReward {
                        item: x.item_name,
                        rarity: x.rarity,
                        chance: x.chance,
                    })
                    .collect(),
            })
        })
        .collect();

    Ok(DropData {
        info: None,
        missions,
        relics,
    })
}

/// Combine one reward table's rows per item.
///
/// - The same item can be listed several times; each row is a real entry (the table only
///   adds up to 100% with all of them), so their chances are summed.
/// - A few tables (Duviri, some event nodes) are several 100% tables merged into one and
///   add up to 200%+. Those are scaled back to "chance per reward" by dividing by the
///   number of tables, so they compare fairly with normal tables.
fn merge_rows(rotation: Option<String>, rows: Vec<RawReward>) -> Vec<MissionReward> {
    let total: f64 = rows.iter().map(|r| r.chance).sum();
    let tables = (total / 100.0).round().max(1.0);

    let mut order = Vec::new();
    let mut merged: HashMap<String, (String, f64)> = HashMap::new();
    for r in rows {
        let entry = merged.entry(r.item_name.clone()).or_insert_with(|| {
            order.push(r.item_name.clone());
            (r.rarity.clone(), 0.0)
        });
        entry.1 += r.chance;
    }
    order
        .into_iter()
        .map(|item| {
            let (rarity, chance) = merged.remove(&item).expect("item was inserted");
            MissionReward {
                rotation: rotation.clone(),
                item,
                rarity,
                chance: (chance / tables).min(100.0),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "missionRewards": {
        "Void": {
          "Hepit": {"gameMode": "Capture", "isEvent": false, "rewards": [
            {"itemName": "Lith P10 Relic", "rarity": "Rare", "chance": 6.67},
            {"itemName": "Lith P10 Relic", "rarity": "Rare", "chance": 6.67},
            {"itemName": "Lith V12 Relic", "rarity": "Rare", "chance": 86.66}
          ]},
          "Ani": {"gameMode": "Survival", "isEvent": false, "rewards": {
            "A": [{"itemName": "Lith V12 Relic", "rarity": "Common", "chance": 100}],
            "C": [{"itemName": "Axi A6 Relic", "rarity": "Rare", "chance": 50},
                  {"itemName": "Axi A6 Relic", "rarity": "Rare", "chance": 50},
                  {"itemName": "Neo N1 Relic", "rarity": "Rare", "chance": 100}]
          }}
        }
      },
      "relics": [
        {"tier": "Axi", "relicName": "A6", "state": "Intact", "rewards": [
          {"itemName": "Atlas Prime Neuroptics Blueprint", "rarity": "Rare", "chance": 2}]},
        {"tier": "Requiem", "state": "Intact", "rewards": []}
      ]
    }"#;

    #[test]
    fn parses_and_merges() {
        let data = parse_all(SAMPLE.as_bytes()).unwrap();
        assert_eq!(data.missions.len(), 2);

        let hepit = data.missions.iter().find(|m| m.node == "Hepit").unwrap();
        assert_eq!(hepit.game_mode, "Capture");
        let p10 = hepit
            .rewards
            .iter()
            .find(|r| r.item == "Lith P10 Relic")
            .unwrap();
        assert!(
            (p10.chance - 13.34).abs() < 1e-9,
            "duplicate rows are summed"
        );
        assert_eq!(p10.rotation, None);

        let ani = data.missions.iter().find(|m| m.node == "Ani").unwrap();
        let axi = ani
            .rewards
            .iter()
            .find(|r| r.item == "Axi A6 Relic")
            .unwrap();
        assert_eq!(axi.rotation.as_deref(), Some("C"));
        // Rotation C adds up to 200%: two merged tables, so 100% / 2.
        assert!((axi.chance - 50.0).abs() < 1e-9);

        assert_eq!(data.relics.len(), 1, "nameless relic skipped");
        assert_eq!(data.relics[0].full_name(), "Axi A6 Relic");
    }
}
