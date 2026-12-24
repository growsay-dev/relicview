//! Missions on a timer: Void Fissures, the Sortie, the Archon Hunt, alerts, invasions,
//! Kuva missions and Arbitration.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::shared_lib::json::{array, flag, number, reward_text, text, timestamp};

/// A Void Fissure: a mission that lets relics be opened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fissure {
    pub tier: FissureTier,
    /// e.g. "Tuvul Commons (Zariman)". Some come as internal codes ("TauNode155").
    pub node: String,
    /// e.g. "Void Cascade".
    pub mission_type: String,
    /// e.g. "Corpus".
    pub enemy: Option<String>,
    pub kind: FissureKind,
    pub expiry: Timestamp,
}

/// Which relics a fissure opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FissureTier {
    Lith,
    Meso,
    Neo,
    Axi,
    Requiem,
    /// Opens any relic.
    Omnia,
}

impl FissureTier {
    pub const ALL: [FissureTier; 6] = [
        FissureTier::Lith,
        FissureTier::Meso,
        FissureTier::Neo,
        FissureTier::Axi,
        FissureTier::Requiem,
        FissureTier::Omnia,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FissureTier::Lith => "Lith",
            FissureTier::Meso => "Meso",
            FissureTier::Neo => "Neo",
            FissureTier::Axi => "Axi",
            FissureTier::Requiem => "Requiem",
            FissureTier::Omnia => "Omnia",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        FissureTier::ALL
            .into_iter()
            .find(|t| t.label().eq_ignore_ascii_case(text))
    }
}

/// Normal star chart, Steel Path, or a Railjack Void Storm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FissureKind {
    Normal,
    SteelPath,
    VoidStorm,
}

impl FissureKind {
    pub const ALL: [FissureKind; 3] = [
        FissureKind::Normal,
        FissureKind::SteelPath,
        FissureKind::VoidStorm,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FissureKind::Normal => "Normal",
            FissureKind::SteelPath => "Steel Path",
            FissureKind::VoidStorm => "Void Storm",
        }
    }
}

/// One mission of a Sortie or Archon Hunt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageMission {
    /// e.g. "Defense".
    pub mission_type: String,
    /// e.g. "Stephano (Uranus)".
    pub node: String,
    /// The Sortie's condition, e.g. "Augmented Enemy Armor". None for Archon Hunts.
    pub modifier: Option<String>,
    pub modifier_description: Option<String>,
}

/// Today's Sortie or this week's Archon Hunt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StagedMissions {
    /// e.g. "Tyl Regor" or "Archon Amar". Empty if the API doesn't say.
    pub boss: String,
    /// e.g. "Grineer" or "Narmer".
    pub faction: Option<String>,
    pub missions: Vec<StageMission>,
    pub expiry: Timestamp,
}

/// A limited-time alert mission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    /// e.g. "Gift From The Lotus".
    pub name: Option<String>,
    pub mission_type: String,
    pub node: String,
    pub faction: Option<String>,
    /// e.g. "15-20".
    pub levels: Option<String>,
    pub reward: Option<String>,
    pub expiry: Timestamp,
}

/// An ongoing invasion: two factions fight over a node, each side offering a reward.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invasion {
    pub node: String,
    /// e.g. "Corpus Siege".
    pub description: String,
    pub attacker: InvasionSide,
    pub defender: InvasionSide,
    /// How far the attacker has pushed, 0-100 (50 = even).
    pub attacker_progress: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvasionSide {
    pub faction: String,
    /// What fighting for this side earns. None when it offers nothing (Infested attackers).
    pub reward: Option<String>,
}

/// A Kuva Siphon or Arbitration mission, from the community's mission log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpecialMission {
    pub mission_type: String,
    pub node: String,
    pub enemy: Option<String>,
    pub expiry: Timestamp,
}

pub(super) fn read_fissures(root: &Value) -> Vec<Fissure> {
    let mut fissures: Vec<Fissure> = array(root, "fissures")
        .iter()
        .filter(|f| !flag(f, "expired"))
        .filter_map(|f| {
            let kind = if flag(f, "isStorm") {
                FissureKind::VoidStorm
            } else if flag(f, "isHard") {
                FissureKind::SteelPath
            } else {
                FissureKind::Normal
            };
            let node = text(f, "node")?;
            Some(Fissure {
                tier: FissureTier::parse(&text(f, "tier")?)?,
                // Unresolved nodes repeat the node code as the enemy.
                enemy: text(f, "enemy").filter(|e| *e != node),
                node,
                mission_type: text(f, "missionType")?,
                kind,
                expiry: timestamp(f, "expiry")?,
            })
        })
        .collect();
    fissures.sort_by_key(|f| (f.tier, f.expiry));
    fissures
}

pub(super) fn read_sortie(root: &Value) -> Option<StagedMissions> {
    let sortie = root.get("sortie")?;
    let missions = array(sortie, "variants")
        .iter()
        .filter_map(|v| {
            Some(StageMission {
                mission_type: text(v, "missionType")?,
                node: text(v, "node")?,
                modifier: text(v, "modifier"),
                modifier_description: text(v, "modifierDescription"),
            })
        })
        .collect();
    Some(StagedMissions {
        boss: text(sortie, "boss").unwrap_or_default(),
        faction: text(sortie, "faction"),
        missions,
        expiry: timestamp(sortie, "expiry")?,
    })
}

pub(super) fn read_archon_hunt(root: &Value) -> Option<StagedMissions> {
    let hunt = root.get("archonHunt")?;
    let missions = array(hunt, "missions")
        .iter()
        .filter_map(|m| {
            Some(StageMission {
                mission_type: text(m, "type")?,
                node: text(m, "node")?,
                modifier: None,
                modifier_description: None,
            })
        })
        .collect();
    Some(StagedMissions {
        boss: text(hunt, "boss").unwrap_or_else(|| "Archon".to_owned()),
        faction: text(hunt, "faction"),
        missions,
        expiry: timestamp(hunt, "expiry")?,
    })
}

pub(super) fn read_alerts(root: &Value) -> Vec<Alert> {
    array(root, "alerts")
        .iter()
        .filter_map(|a| {
            let mission = a.get("mission")?;
            let levels = match (
                number(mission, "minEnemyLevel"),
                number(mission, "maxEnemyLevel"),
            ) {
                (Some(min), Some(max)) => Some(format!("{min}-{max}")),
                _ => None,
            };
            Some(Alert {
                name: text(mission, "description"),
                mission_type: text(mission, "type")?,
                node: text(mission, "node")?,
                // Some come as internal codes ("FC_TAU_SENTIENT"), which aren't shown.
                faction: text(mission, "faction").filter(|f| !f.starts_with("FC_")),
                levels,
                reward: mission.get("reward").and_then(reward_text),
                expiry: timestamp(a, "expiry")?,
            })
        })
        .collect()
}

pub(super) fn read_invasions(root: &Value) -> Vec<Invasion> {
    array(root, "invasions")
        .iter()
        // Finished invasions linger in the data for a while.
        .filter(|i| !flag(i, "completed"))
        .filter_map(|i| {
            let side = |field: &str| -> Option<InvasionSide> {
                let side = i.get(field)?;
                Some(InvasionSide {
                    faction: text(side, "faction")?,
                    reward: side.get("reward").and_then(reward_text),
                })
            };
            Some(Invasion {
                node: text(i, "node")?,
                description: text(i, "desc").unwrap_or_else(|| "Invasion".to_owned()),
                attacker: side("attacker")?,
                defender: side("defender")?,
                // "completion" is the attacker's share in percent, sometimes slightly
                // outside 0-100.
                attacker_progress: number(i, "completion").map(|c| c.clamp(0.0, 100.0)),
            })
        })
        .collect()
}

pub(super) fn read_kuva(root: &Value) -> Vec<SpecialMission> {
    array(root, "kuva")
        .iter()
        .filter_map(read_special)
        .collect()
}

pub(super) fn read_arbitration(root: &Value) -> Option<SpecialMission> {
    let arbitration = root.get("arbitration")?;
    // The API marks a missing Arbitration as expired, with an "Unknown" mission.
    if flag(arbitration, "expired") || text(arbitration, "type").as_deref() == Some("Unknown") {
        return None;
    }
    read_special(arbitration)
}

fn read_special(m: &Value) -> Option<SpecialMission> {
    Some(SpecialMission {
        mission_type: text(m, "type")?,
        node: text(m, "node")?,
        enemy: text(m, "enemy"),
        expiry: timestamp(m, "expiry")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_fissures_by_tier_and_kind() {
        let root = json!({"fissures": [
            {"node": "Ani (Void)", "missionType": "Survival", "enemy": "Corrupted",
             "tier": "Meso", "isHard": true, "expiry": "2026-12-24T04:00:00Z"},
            {"node": "TauNode155", "missionType": "Defense", "enemy": "TauNode155",
             "tier": "Omnia", "expiry": "2026-12-24T03:22:07Z"},
            {"node": "Ogal (Earth Proxima)", "missionType": "Skirmish", "enemy": "Grineer",
             "tier": "Lith", "isStorm": true, "expiry": "2026-12-24T05:00:00Z"},
            {"node": "x", "missionType": "y", "tier": "Vanguard", "expiry": "2026-12-24T05:00:00Z"}
        ]});
        let fissures = read_fissures(&root);
        let summary: Vec<_> = fissures.iter().map(|f| (f.tier, f.kind)).collect();
        assert_eq!(
            summary,
            [
                (FissureTier::Lith, FissureKind::VoidStorm),
                (FissureTier::Meso, FissureKind::SteelPath),
                (FissureTier::Omnia, FissureKind::Normal),
            ]
        );
        assert_eq!(fissures[2].enemy, None, "a node code isn't an enemy");
    }

    #[test]
    fn reads_sortie_alerts_and_invasions() {
        let root = json!({
            "sortie": {"boss": "Tyl Regor", "faction": "Grineer", "expiry": "2026-12-24T17:00:00Z",
                "variants": [{"missionType": "Defense", "node": "Stephano (Uranus)",
                    "modifier": "Augmented Enemy Armor", "modifierDescription": "More armor."}]},
            "alerts": [{"expiry": "2026-12-26T16:00:00Z", "mission": {
                "description": "Gift From The Lotus", "node": "Olympus (Mars)", "type": "Disruption",
                "faction": "Grineer", "minEnemyLevel": 15, "maxEnemyLevel": 20,
                "reward": {"countedItems": [{"type": "Forma Umbra", "count": 1}], "credits": 10000}}}],
            "invasions": [
                {"node": "Cinxia (Ceres)", "desc": "Corpus Siege", "completed": true,
                 "attacker": {"faction": "Corpus"}, "defender": {"faction": "Grineer"}},
                {"node": "Naamah (Europa)", "desc": "Infested Outbreak", "completion": 40.9,
                 "attacker": {"faction": "Infested", "reward": {"countedItems": []}},
                 "defender": {"faction": "Corpus", "reward": {"countedItems": [
                     {"type": "Mutagen Mass", "count": 3}]}}}
            ],
            "arbitration": {"type": "Unknown", "node": "SolNode000", "expired": true,
                "expiry": "+275760-09-13T00:00:00.000Z"}
        });
        let sortie = read_sortie(&root).unwrap();
        assert_eq!(
            sortie.missions[0].modifier.as_deref(),
            Some("Augmented Enemy Armor")
        );
        let alerts = read_alerts(&root);
        assert_eq!(alerts[0].levels.as_deref(), Some("15-20"));
        assert_eq!(
            alerts[0].reward.as_deref(),
            Some("Forma Umbra + 10,000 credits")
        );
        let invasions = read_invasions(&root);
        assert_eq!(invasions.len(), 1, "finished invasions are left out");
        assert_eq!(invasions[0].attacker.reward, None);
        assert_eq!(
            invasions[0].defender.reward.as_deref(),
            Some("3 × Mutagen Mass")
        );
        assert_eq!(read_arbitration(&root), None);
    }
}
