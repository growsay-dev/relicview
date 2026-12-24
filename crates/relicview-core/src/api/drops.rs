//! Client for the full drop-table dump at drops.warframestat.us.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use reqwest::Client;

use super::http;
use serde::Deserialize;

use crate::config::ApiConfig;
use crate::models::{
    BountyReward, DataInfo, DropData, EnemyResourceDrop, MissionNode, MissionReward, OtherDrop,
    OtherDropKind, RelicReward, RelicTable,
};
use crate::railjack::RailjackNodes;

#[derive(Clone)]
pub struct DropDataClient {
    http: Client,
    base_url: String,
}

impl DropDataClient {
    pub fn new(cfg: &ApiConfig) -> Result<Self> {
        Ok(Self {
            http: http::client(cfg.download_timeout_secs)?,
            base_url: cfg.drops_base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Small file with the dump's hash: cheap to check before downloading everything.
    pub async fn info(&self) -> Result<DataInfo> {
        let url = format!("{}/data/info.json", self.base_url);
        http::get_json(&self.http, &url, http::MAX_SMALL_BYTES).await
    }

    /// Download and normalize the whole dump.
    pub async fn all(&self) -> Result<DropData> {
        let url = format!("{}/data/all.json", self.base_url);
        let bytes = http::get(&self.http, &url, http::MAX_DUMP_BYTES).await?;
        parse_all(&bytes)
    }
}

// ---- Raw JSON shape (only the parts we use) ----

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAll {
    mission_rewards: BTreeMap<String, BTreeMap<String, RawNode>>,
    relics: Vec<RawRelic>,
    #[serde(default)]
    resource_by_avatar: Vec<RawEnemyDrops>,
    #[serde(default)]
    zariman_rewards: Vec<RawBounty>,
    #[serde(default)]
    entrati_lab_rewards: Vec<RawBounty>,
    #[serde(default)]
    hex_rewards: Vec<RawBounty>,
    #[serde(default)]
    cetus_bounty_rewards: Vec<RawBounty>,
    #[serde(default)]
    solaris_bounty_rewards: Vec<RawBounty>,
    #[serde(default)]
    deimos_rewards: Vec<RawBounty>,
    /// Enemies that drop each blueprint.
    #[serde(default)]
    blueprint_locations: Vec<RawBlueprintLocation>,
    #[serde(default)]
    key_rewards: Vec<RawKey>,
    /// Special missions' rewards, e.g. Arbitrations'.
    #[serde(default)]
    transient_rewards: Vec<RawSpecialMission>,
    #[serde(default)]
    sortie_rewards: Vec<RawReward>,
}

/// The enemies that drop one blueprint.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawBlueprintLocation {
    blueprint_name: String,
    enemies: Vec<RawBlueprintEnemy>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawBlueprintEnemy {
    enemy_name: String,
    #[serde(default)]
    rarity: String,
    /// Percent chance per kill: the enemy's chance to drop a blueprint at all, times
    /// this blueprint's share of its drops.
    chance: f64,
}

/// A key mission's rewards, by rotation.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKey {
    key_name: String,
    rewards: BTreeMap<String, Vec<RawReward>>,
}

/// A special mission's rewards; rotating ones say their rotation on each row.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSpecialMission {
    objective_name: String,
    rewards: Vec<RawSpecialReward>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSpecialReward {
    rotation: Option<String>,
    item_name: String,
    #[serde(default)]
    rarity: String,
    chance: f64,
}

/// One bounty level's rewards, by rotation.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawBounty {
    bounty_level: String,
    rewards: BTreeMap<String, Vec<RawBountyReward>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawBountyReward {
    item_name: String,
    #[serde(default)]
    rarity: String,
    chance: f64,
    stage: Option<String>,
}

/// Resources one enemy ("avatar") drops.
#[derive(Deserialize)]
struct RawEnemyDrops {
    source: String,
    items: Vec<RawEnemyItem>,
}

#[derive(Deserialize)]
struct RawEnemyItem {
    item: String,
    /// A few entries have none (e.g. "Legendary" drops of Orokin Storage Containers).
    chance: Option<f64>,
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

    // "Venus" -> "Venus Proxima" for Railjack missions (see `crate::railjack`).
    let railjack_nodes = RailjackNodes::from_missions(
        missions
            .iter()
            .map(|m| (m.node.as_str(), m.game_mode.as_str())),
    );
    for mission in &mut missions {
        mission.planet = railjack_nodes.planet_name(&mission.planet, &mission.node);
    }

    let mut relics: Vec<RelicTable> = raw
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

    fix_relic_rarities(&mut relics);

    let enemy_resources = raw
        .resource_by_avatar
        .into_iter()
        .flat_map(|enemy| {
            enemy.items.into_iter().filter_map(move |item| {
                Some(EnemyResourceDrop {
                    enemy: enemy.source.clone(),
                    resource: item.item,
                    chance: item.chance?,
                })
            })
        })
        .collect();

    let bounty_tables = [
        ("zarimanRewards", raw.zariman_rewards),
        ("entratiLabRewards", raw.entrati_lab_rewards),
        ("hexRewards", raw.hex_rewards),
        ("cetusBountyRewards", raw.cetus_bounty_rewards),
        ("solarisBountyRewards", raw.solaris_bounty_rewards),
        ("deimosRewards", raw.deimos_rewards),
    ];
    let bounty_rewards = bounty_tables
        .into_iter()
        .flat_map(|(table, levels)| {
            levels
                .into_iter()
                .flat_map(move |level| bounty_level_rewards(table, level))
        })
        .collect();

    let mut other_drops = Vec::new();
    for location in raw.blueprint_locations {
        for enemy in location.enemies {
            other_drops.push(OtherDrop {
                kind: OtherDropKind::Enemy,
                source: enemy.enemy_name,
                rotation: None,
                item: location.blueprint_name.clone(),
                rarity: enemy.rarity,
                chance: enemy.chance,
            });
        }
    }
    for key in raw.key_rewards {
        for (rotation, rows) in key.rewards {
            let rewards = merge_rows(Some(rotation), rows);
            other_drops.extend(other_drops_from(OtherDropKind::Key, &key.key_name, rewards));
        }
    }
    for mission in raw.transient_rewards {
        // Rows of every rotation are in one list: one table per rotation.
        let mut by_rotation: BTreeMap<Option<String>, Vec<RawReward>> = BTreeMap::new();
        for row in mission.rewards {
            by_rotation
                .entry(row.rotation)
                .or_default()
                .push(RawReward {
                    item_name: row.item_name,
                    rarity: row.rarity,
                    chance: row.chance,
                });
        }
        for (rotation, rows) in by_rotation {
            let rewards = merge_rows(rotation, rows);
            let source = &mission.objective_name;
            other_drops.extend(other_drops_from(OtherDropKind::Special, source, rewards));
        }
    }
    let sortie = merge_rows(None, raw.sortie_rewards);
    other_drops.extend(other_drops_from(OtherDropKind::Sortie, "Sortie", sortie));

    Ok(DropData {
        info: None,
        missions,
        relics,
        enemy_resources,
        bounty_rewards,
        other_drops,
    })
}

/// One reward table's merged rows as [`OtherDrop`]s from `source`.
fn other_drops_from(
    kind: OtherDropKind,
    source: &str,
    rewards: Vec<MissionReward>,
) -> impl Iterator<Item = OtherDrop> {
    rewards.into_iter().map(move |r| OtherDrop {
        kind,
        source: source.to_owned(),
        rotation: r.rotation,
        item: r.item,
        rarity: r.rarity,
        chance: r.chance,
    })
}

/// Replace the data's unreliable relic rarity labels with ones worked out from each
/// relic's Intact chances (see [`crate::rarity`]). An item gets the same rarity at every
/// refinement.
fn fix_relic_rarities(tables: &mut [RelicTable]) {
    // Rarity of each item, per relic: (relic full name, item) -> rarity.
    let mut rarities: HashMap<(String, String), &'static str> = HashMap::new();
    for intact in tables.iter().filter(|t| t.refinement == "Intact") {
        let chances = intact.rewards.iter().map(|r| (r.item.as_str(), r.chance));
        let Some(by_item) = crate::rarity::rarities_from_intact_chances(chances) else {
            continue; // not a standard relic: keep the data's labels
        };
        for (item, rarity) in by_item {
            rarities.insert((intact.full_name(), item.to_owned()), rarity);
        }
    }

    for table in tables.iter_mut() {
        let relic = table.full_name();
        for reward in &mut table.rewards {
            if let Some(rarity) = rarities.get(&(relic.clone(), reward.item.clone())) {
                reward.rarity = (*rarity).to_owned();
            }
        }
    }
}

/// A bounty level's rewards, one table per rotation and stage, with repeated rows merged
/// like mission rewards.
fn bounty_level_rewards(table: &str, level: RawBounty) -> Vec<BountyReward> {
    let level_name = level.bounty_level;
    let mut groups: BTreeMap<(String, Option<String>), Vec<RawReward>> = BTreeMap::new();
    for (rotation, rows) in level.rewards {
        for row in rows {
            groups
                .entry((rotation.clone(), row.stage))
                .or_default()
                .push(RawReward {
                    item_name: row.item_name,
                    rarity: row.rarity,
                    chance: row.chance,
                });
        }
    }
    groups
        .into_iter()
        .flat_map(|((rotation, stage), rows)| {
            let level_name = &level_name;
            merge_rows(Some(rotation), rows)
                .into_iter()
                .map(move |r| BountyReward {
                    table: table.to_owned(),
                    level: level_name.clone(),
                    rotation: r.rotation,
                    stage: stage.clone(),
                    item: r.item,
                    rarity: r.rarity,
                    chance: r.chance,
                })
        })
        .collect()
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
      ],
      "resourceByAvatar": [
        {"source": "Raptor", "items": [{"item": "Neural Sensors", "rarity": "Common", "chance": 50}]},
        {"source": "Orokin Storage Container", "items": [
          {"item": "Asterite", "rarity": "Legendary", "chance": null}]}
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

        let raptor = EnemyResourceDrop {
            enemy: "Raptor".into(),
            resource: "Neural Sensors".into(),
            chance: 50.0,
        };
        assert_eq!(
            data.enemy_resources,
            [raptor],
            "drops without a chance are skipped"
        );
    }

    #[test]
    fn relic_rarities_come_from_the_intact_chances_not_the_labels() {
        // Neo A17 as the data has it: Commons labeled "Uncommon", and at Radiant the
        // Rare labeled "Uncommon" too.
        let json = r#"{"missionRewards": {}, "relics": [
          {"tier": "Neo", "relicName": "A17", "state": "Intact", "rewards": [
            {"itemName": "Afentis Prime Blueprint", "rarity": "Rare", "chance": 2},
            {"itemName": "Alternox Prime Barrel", "rarity": "Uncommon", "chance": 11},
            {"itemName": "2X Forma Blueprint", "rarity": "Uncommon", "chance": 11},
            {"itemName": "Kullervo Prime Blueprint", "rarity": "Uncommon", "chance": 25.33},
            {"itemName": "Sarofang Prime Handle", "rarity": "Uncommon", "chance": 25.33},
            {"itemName": "Daikyu Prime String", "rarity": "Uncommon", "chance": 25.33}]},
          {"tier": "Neo", "relicName": "A17", "state": "Radiant", "rewards": [
            {"itemName": "Afentis Prime Blueprint", "rarity": "Uncommon", "chance": 10},
            {"itemName": "Kullervo Prime Blueprint", "rarity": "Uncommon", "chance": 16.67}]}
        ]}"#;
        let data = parse_all(json.as_bytes()).unwrap();
        let rarity = |refinement: &str, item: &str| {
            let table = data
                .relics
                .iter()
                .find(|t| t.refinement == refinement)
                .unwrap();
            let reward = table.rewards.iter().find(|r| r.item == item).unwrap();
            reward.rarity.clone()
        };
        assert_eq!(rarity("Intact", "Kullervo Prime Blueprint"), "Common");
        assert_eq!(rarity("Intact", "2X Forma Blueprint"), "Uncommon");
        assert_eq!(rarity("Intact", "Afentis Prime Blueprint"), "Rare");
        assert_eq!(rarity("Radiant", "Kullervo Prime Blueprint"), "Common");
        assert_eq!(rarity("Radiant", "Afentis Prime Blueprint"), "Rare");
    }

    #[test]
    fn bounty_reward_tables_are_read_with_their_rotation_and_stage() {
        let json = r#"{"missionRewards": {}, "relics": [],
          "zarimanRewards": [{"bountyLevel": "Level  50 - 55 Zariman Bounty", "rewards": {
            "A": [], "B": [],
            "C": [{"itemName": "500 Endo", "rarity": "Uncommon", "chance": 17.39,
                   "stage": "Final stage"}]}}],
          "hexRewards": [{"bountyLevel": "Level  55 - 60 WF1999 Bounty", "rewards": {
            "C": [{"itemName": "600 Endo", "rarity": "Uncommon", "chance": 19.51,
                   "stage": "Final stage"}]}}]
        }"#;
        let data = parse_all(json.as_bytes()).unwrap();
        assert_eq!(
            data.bounty_rewards,
            [
                BountyReward {
                    table: "zarimanRewards".into(),
                    level: "Level  50 - 55 Zariman Bounty".into(),
                    rotation: Some("C".into()),
                    stage: Some("Final stage".into()),
                    item: "500 Endo".into(),
                    rarity: "Uncommon".into(),
                    chance: 17.39,
                },
                BountyReward {
                    table: "hexRewards".into(),
                    level: "Level  55 - 60 WF1999 Bounty".into(),
                    rotation: Some("C".into()),
                    stage: Some("Final stage".into()),
                    item: "600 Endo".into(),
                    rarity: "Uncommon".into(),
                    chance: 19.51,
                },
            ]
        );
    }

    #[test]
    fn enemy_key_special_and_sortie_rewards_are_read() {
        let json = r#"{"missionRewards": {}, "relics": [],
          "blueprintLocations": [{"itemName": "Hildryn Neuroptics Blueprint",
            "blueprintName": "Hildryn Neuroptics Blueprint", "enemies": [
              {"enemyName": "Exploiter Orb", "enemyItemDropChance": 100,
               "enemyBlueprintDropChance": 100, "rarity": "Uncommon", "chance": 38.72}]}],
          "keyRewards": [{"keyName": "Recover The Orokin Archive", "rewards": {
            "A": [{"itemName": "Vitality", "rarity": "Uncommon", "chance": 100}]}}],
          "transientRewards": [{"objectiveName": "Arbitrations", "rewards": [
            {"rotation": "A", "itemName": "Endo", "rarity": "Common", "chance": 60},
            {"rotation": "A", "itemName": "Endo", "rarity": "Common", "chance": 40},
            {"rotation": "C", "itemName": "Vitus Essence", "rarity": "Rare", "chance": 100}]}],
          "sortieRewards": [{"itemName": "Riven Mod", "rarity": "Rare", "chance": 100}]
        }"#;
        let data = parse_all(json.as_bytes()).unwrap();
        let find = |kind: OtherDropKind, item: &str| {
            let found = data
                .other_drops
                .iter()
                .find(|d| d.kind == kind && d.item == item);
            found
                .unwrap_or_else(|| panic!("no {kind:?} drop of {item}"))
                .clone()
        };
        let orb = find(OtherDropKind::Enemy, "Hildryn Neuroptics Blueprint");
        assert_eq!((orb.source.as_str(), orb.chance), ("Exploiter Orb", 38.72));
        let key = find(OtherDropKind::Key, "Vitality");
        assert_eq!(key.source, "Recover The Orokin Archive");
        assert_eq!(key.rotation.as_deref(), Some("A"));
        let endo = find(OtherDropKind::Special, "Endo");
        assert_eq!(
            endo.chance, 100.0,
            "repeated rows of one rotation are summed"
        );
        let essence = find(OtherDropKind::Special, "Vitus Essence");
        assert_eq!(essence.rotation.as_deref(), Some("C"));
        assert_eq!(find(OtherDropKind::Sortie, "Riven Mod").source, "Sortie");
    }
}
