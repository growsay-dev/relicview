//! Reward boards for the places whose bounties the game picks itself: the Holdfasts
//! (Zariman), Cavia (Albrecht's Laboratories), the Hex (1999) and Fornax.
//!
//! For these, the world state only has a random seed (the game builds the bounties
//! from it on the player's computer) and when the board changes. So RelicView can't
//! show which bounties are up, only what each can reward, from the drop tables:
//! - the Holdfasts, Cavia and the Hex have reward tables by bounty level;
//! - Fornax has none, but its missions are in the drop tables like any planet's, with
//!   rewards by rotation.

use serde::{Deserialize, Serialize};

use crate::models::{BountyReward, MissionNode};

/// One place's board, e.g. Fornax.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RewardBoard {
    /// As the world state names its syndicate, e.g. "The Holdfasts" or
    /// "TauFornaxSyndicate": used to find when the board changes.
    pub syndicate: String,
    /// Shown as the board's title, e.g. "Fornax".
    pub title: String,
    /// Where its bounties are picked up, e.g. "Chrysalith (Zariman)".
    pub place: String,
    /// What the tiers are: bounty levels, or missions.
    pub kind: BoardKind,
    pub tiers: Vec<RewardTier>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoardKind {
    /// Reward tables by bounty level.
    BountyLevels,
    /// The place's missions, with their rewards by rotation.
    Missions,
}

/// One bounty level or mission, e.g. "Level 50–55" or "Survival · Manifold 90-Bf To
/// Elder Rustgarden".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RewardTier {
    pub name: String,
    /// One group per rotation (and stage), in order.
    pub groups: Vec<RewardGroup>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RewardGroup {
    /// e.g. "Rotation C" or "Rotation C · Final stage". None for a mission with a single
    /// end-of-mission reward table.
    pub label: Option<String>,
    /// Most likely first.
    pub rewards: Vec<Reward>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reward {
    pub item: String,
    /// Percent.
    pub chance: f64,
}

impl RewardTier {
    /// Every item it can reward.
    pub fn items(&self) -> impl Iterator<Item = &str> {
        self.groups
            .iter()
            .flat_map(|g| g.rewards.iter().map(|r| r.item.as_str()))
    }
}

/// A board whose rewards come from one of the drop tables' bounty sections.
struct BountyBoard {
    /// The drop tables' section, e.g. "zarimanRewards".
    table: &'static str,
    /// The board's syndicate as warframestat.us names it (where its change time is).
    syndicate: &'static str,
    title: &'static str,
    place: &'static str,
    /// How much higher the levels are in the game than in the drop tables' names.
    level_shift: u32,
}

const BOUNTY_BOARDS: [BountyBoard; 3] = [
    BountyBoard {
        table: "zarimanRewards",
        syndicate: "The Holdfasts",
        title: "The Holdfasts",
        place: "Chrysalith (Zariman)",
        level_shift: 0,
    },
    BountyBoard {
        table: "entratiLabRewards",
        syndicate: "Cavia",
        title: "Cavia",
        place: "Sanctum Anatomica (Deimos)",
        level_shift: 0,
    },
    BountyBoard {
        table: "hexRewards",
        syndicate: "The Hex",
        title: "The Hex",
        place: "Höllvania Central Mall (1999)",
        // The drop tables name the Hex's levels 55-60 up to 115-120, but DE's Public
        // Export (ExportRegions) puts every Höllvania node at 65-70, and the game shows
        // 65-70 up to 125-130.
        level_shift: 10,
    },
];

/// Fornax's planet name in the drop tables, and its syndicate in the world state.
pub const FORNAX_PLANET: &str = "Fornax";
const FORNAX_SYNDICATE: &str = "TauFornaxSyndicate";

/// All four boards, built from the stored drop data. Boards with nothing in the data are
/// left out.
pub fn boards(bounty_rewards: &[BountyReward], fornax: &[MissionNode]) -> Vec<RewardBoard> {
    let mut boards: Vec<RewardBoard> = BOUNTY_BOARDS
        .iter()
        .map(|board| RewardBoard {
            syndicate: board.syndicate.to_owned(),
            title: board.title.to_owned(),
            place: board.place.to_owned(),
            kind: BoardKind::BountyLevels,
            tiers: bounty_tiers(
                bounty_rewards.iter().filter(|r| r.table == board.table),
                board.level_shift,
            ),
        })
        .collect();
    boards.push(RewardBoard {
        syndicate: FORNAX_SYNDICATE.to_owned(),
        title: "Fornax".to_owned(),
        place: "Fornax (Tau)".to_owned(),
        kind: BoardKind::Missions,
        tiers: fornax_tiers(fornax),
    });
    boards.retain(|b| !b.tiers.is_empty());
    boards
}

/// "Level  50 - 55 Zariman Bounty" -> "Level 50–55" (the first two numbers: the Hex's
/// are "Level  55 - 60 WF1999 Bounty"), raised by `shift`. Other wordings are kept, tidied.
fn level_name(raw: &str, shift: u32) -> String {
    let numbers: Vec<u32> = raw
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect();
    match numbers.as_slice() {
        [low, high, ..] if raw.trim_start().starts_with("Level") => {
            format!("Level {}–{}", low + shift, high + shift)
        }
        _ => raw.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

/// The first number in a level, for putting levels in order.
fn level_order(raw: &str) -> u32 {
    raw.split(|c: char| !c.is_ascii_digit())
        .find_map(|part| part.parse().ok())
        .unwrap_or(u32::MAX)
}

/// Group a board's rewards by level, then by rotation and stage.
fn bounty_tiers<'a>(
    rows: impl Iterator<Item = &'a BountyReward>,
    level_shift: u32,
) -> Vec<RewardTier> {
    let mut levels: Vec<(String, Vec<&BountyReward>)> = Vec::new();
    for row in rows {
        match levels.iter_mut().find(|(level, _)| *level == row.level) {
            Some((_, rewards)) => rewards.push(row),
            None => levels.push((row.level.clone(), vec![row])),
        }
    }
    levels.sort_by_key(|(level, _)| level_order(level));
    levels
        .into_iter()
        .map(|(level, rows)| {
            let groups = group_rewards(
                rows.iter()
                    .map(|r| (bounty_group_label(r), &r.item, r.chance)),
            );
            RewardTier {
                name: level_name(&level, level_shift),
                groups,
            }
        })
        .collect()
}

/// "Rotation C · Final stage", from what the row has.
fn bounty_group_label(row: &BountyReward) -> Option<String> {
    let parts: Vec<String> = [
        row.rotation.as_ref().map(|r| format!("Rotation {r}")),
        row.stage.clone(),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Fornax's missions: its own ones (named after their mission type) alphabetically,
/// then the routes between its areas ("Manifold 90-Bf To Elder Rustgarden").
fn fornax_tiers(missions: &[MissionNode]) -> Vec<RewardTier> {
    let mut missions: Vec<&MissionNode> = missions.iter().collect();
    missions.sort_by_key(|m| (m.node != m.game_mode, m.node.clone()));
    missions.into_iter().map(mission_tier).collect()
}

/// One Fornax mission: "Survival · Manifold 90-Bf To Elder Rustgarden", or just
/// "Survival" when the node is named after its mission type.
fn mission_tier(mission: &MissionNode) -> RewardTier {
    let name = if mission.node == mission.game_mode {
        mission.node.clone()
    } else {
        format!("{} · {}", mission.game_mode, mission.node)
    };
    let groups = group_rewards(mission.rewards.iter().map(|r| {
        let label = r.rotation.as_ref().map(|rot| format!("Rotation {rot}"));
        (label, &r.item, r.chance)
    }));
    RewardTier { name, groups }
}

/// Rewards in groups by label, in first-seen order, each most likely first.
fn group_rewards<'a>(
    rows: impl Iterator<Item = (Option<String>, &'a String, f64)>,
) -> Vec<RewardGroup> {
    let mut groups: Vec<RewardGroup> = Vec::new();
    for (label, item, chance) in rows {
        let reward = Reward {
            item: item.clone(),
            chance,
        };
        match groups.iter_mut().find(|g| g.label == label) {
            Some(group) => group.rewards.push(reward),
            None => groups.push(RewardGroup {
                label,
                rewards: vec![reward],
            }),
        }
    }
    for group in &mut groups {
        group.rewards.sort_by(|a, b| b.chance.total_cmp(&a.chance));
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MissionReward;

    fn bounty(level: &str, item: &str, chance: f64) -> BountyReward {
        BountyReward {
            table: "zarimanRewards".into(),
            level: level.into(),
            rotation: Some("C".into()),
            stage: Some("Final stage".into()),
            item: item.into(),
            rarity: "Uncommon".into(),
            chance,
        }
    }

    fn reward(rotation: &str, item: &str, chance: f64) -> MissionReward {
        MissionReward {
            rotation: Some(rotation.into()),
            item: item.into(),
            rarity: "Rare".into(),
            chance,
        }
    }

    #[test]
    fn bounty_levels_are_in_order_with_tidy_names() {
        assert_eq!(level_name("Level  55 - 60 WF1999 Bounty", 0), "Level 55–60");
        assert_eq!(
            level_name("Level  55 - 60 WF1999 Bounty", 10),
            "Level 65–70"
        );
        let rows = [
            bounty("Level  110 - 115 Zariman Bounty", "Ayatan Amber Star", 20.0),
            bounty("Level  50 - 55 Zariman Bounty", "15,000 Credits", 17.39),
            bounty("Level  50 - 55 Zariman Bounty", "Shrill Voca", 30.0),
        ];
        let boards = boards(&rows, &[]);
        assert_eq!(boards.len(), 1, "boards without data are left out");
        let holdfasts = &boards[0];
        assert_eq!(holdfasts.title, "The Holdfasts");
        let names: Vec<_> = holdfasts.tiers.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Level 50–55", "Level 110–115"]);
        let first = &holdfasts.tiers[0].groups[0];
        assert_eq!(first.label.as_deref(), Some("Rotation C · Final stage"));
        assert_eq!(first.rewards[0].item, "Shrill Voca", "most likely first");
    }

    #[test]
    fn fornax_missions_have_rotations() {
        let fornax = [
            MissionNode {
                planet: FORNAX_PLANET.into(),
                node: "Survival".into(),
                game_mode: "Survival".into(),
                is_event: false,
                rewards: vec![
                    reward("A", "3500 Endo", 10.0),
                    reward("C", "Axi A25 Relic", 5.0),
                ],
            },
            MissionNode {
                planet: FORNAX_PLANET.into(),
                node: "Manifold 90-Bf To Elder Rustgarden".into(),
                game_mode: "Survival".into(),
                is_event: false,
                rewards: vec![reward("A", "4000X Chips", 6.0)],
            },
        ];
        let boards = boards(&[], &fornax);
        let fornax = &boards[0];
        assert_eq!(fornax.kind, BoardKind::Missions);
        assert_eq!(fornax.tiers[0].name, "Survival");
        assert_eq!(
            fornax.tiers[1].name,
            "Survival · Manifold 90-Bf To Elder Rustgarden"
        );
        let labels: Vec<_> = fornax.tiers[0]
            .groups
            .iter()
            .map(|g| g.label.as_deref().unwrap())
            .collect();
        assert_eq!(labels, ["Rotation A", "Rotation C"]);
        assert!(fornax.tiers[0].items().any(|i| i == "Axi A25 Relic"));
    }
}
