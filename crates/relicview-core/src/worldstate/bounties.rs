//! Bounties from the open-world syndicates (Ostrons, Solaris United, Entrati, ...) and
//! the faction syndicates' daily missions.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::shared_lib::json::{array, dedup_in_order, text, texts, timestamp};

/// One syndicate's current bounties, e.g. the Ostrons' in Cetus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BountyBoard {
    /// e.g. "Ostrons".
    pub syndicate: String,
    /// Where they're picked up, e.g. "Cetus (Plains of Eidolon)". None for syndicates
    /// RelicView doesn't know.
    pub place: Option<String>,
    pub bounties: Vec<Bounty>,
    /// When the board gets new bounties.
    pub expiry: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bounty {
    /// e.g. "Spy Catcher". Some bounties have no name in the data.
    pub name: Option<String>,
    /// e.g. "5-15".
    pub levels: Option<String>,
    /// Standing for finishing every stage.
    pub standing: Option<u64>,
    /// Mastery rank needed, if any.
    pub min_mastery: Option<u64>,
    /// Everything it can reward, each item once.
    pub rewards: Vec<String>,
}

/// A faction syndicate's missions today, e.g. Steel Meridian's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyndicateNodes {
    pub syndicate: String,
    /// e.g. "Spear (Mars)".
    pub nodes: Vec<String>,
    pub expiry: Timestamp,
}

/// Where each open-world syndicate's bounty board is.
fn bounty_place(syndicate: &str) -> Option<&'static str> {
    Some(match syndicate {
        "Ostrons" => "Cetus (Plains of Eidolon)",
        "Solaris United" => "Fortuna (Orb Vallis)",
        "Entrati" => "Necralisk (Cambion Drift)",
        "The Holdfasts" => "Chrysalith (Zariman)",
        "Cavia" => "Sanctum Anatomica (Deimos)",
        "The Hex" => "Höllvania Central Mall (1999)",
        "TauFornaxSyndicate" => "Fornax (Tau)",
        _ => return None,
    })
}

pub(super) fn read_bounty_boards(root: &Value) -> Vec<BountyBoard> {
    array(root, "syndicateMissions")
        .iter()
        .filter_map(|s| {
            let bounties: Vec<Bounty> = array(s, "jobs").iter().map(read_bounty).collect();
            if bounties.is_empty() {
                return None;
            }
            let syndicate = text(s, "syndicate")?;
            Some(BountyBoard {
                place: bounty_place(&syndicate).map(str::to_owned),
                syndicate,
                bounties,
                expiry: timestamp(s, "expiry")?,
            })
        })
        .collect()
}

fn read_bounty(job: &Value) -> Bounty {
    let levels: Vec<u64> = array(job, "enemyLevels")
        .iter()
        .filter_map(Value::as_u64)
        .collect();
    let standing: u64 = array(job, "standingStages")
        .iter()
        .filter_map(Value::as_u64)
        .sum();
    Bounty {
        name: text(job, "type"),
        levels: match levels.as_slice() {
            [min, max] if min == max => Some(min.to_string()),
            [min, max] => Some(format!("{min}-{max}")),
            _ => None,
        },
        standing: (standing > 0).then_some(standing),
        min_mastery: job
            .get("minMR")
            .and_then(Value::as_u64)
            .filter(|mr| *mr > 0),
        rewards: dedup_in_order(texts(job, "rewardPool")),
    }
}

/// When each syndicate's board changes, by its world-state name, including boards
/// with no bounty list (the game picks those itself, see `crate::reward_boards`).
pub(super) fn read_board_changes(root: &Value) -> BTreeMap<String, Timestamp> {
    array(root, "syndicateMissions")
        .iter()
        .filter_map(|s| Some((text(s, "syndicate")?, timestamp(s, "expiry")?)))
        .collect()
}

pub(super) fn read_syndicate_nodes(root: &Value) -> Vec<SyndicateNodes> {
    array(root, "syndicateMissions")
        .iter()
        .filter_map(|s| {
            let nodes = texts(s, "nodes");
            if nodes.is_empty() {
                return None;
            }
            Some(SyndicateNodes {
                syndicate: text(s, "syndicate")?,
                nodes,
                expiry: timestamp(s, "expiry")?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_bounty_boards_and_syndicate_missions() {
        let root = json!({"syndicateMissions": [
            {"syndicate": "Ostrons", "expiry": "2026-12-24T04:01:12Z", "nodes": [], "jobs": [
                {"type": "Spy Catcher", "enemyLevels": [5, 15], "standingStages": [430, 430, 430],
                 "minMR": 0, "rewardPool": ["Pressure Point", "100X Cryotic", "Pressure Point"]}
            ]},
            {"syndicate": "Steel Meridian", "expiry": "2026-12-24T16:59:00Z", "jobs": [],
             "nodes": ["Spear (Mars)", "Io (Jupiter)"]},
            {"syndicate": "Kahl's Garrison", "expiry": "2026-12-24T16:59:00Z", "jobs": [], "nodes": []}
        ]});
        let boards = read_bounty_boards(&root);
        assert_eq!(boards.len(), 1);
        assert_eq!(
            boards[0].place.as_deref(),
            Some("Cetus (Plains of Eidolon)")
        );
        let spy = &boards[0].bounties[0];
        assert_eq!(spy.levels.as_deref(), Some("5-15"));
        assert_eq!(spy.standing, Some(1290));
        assert_eq!(spy.min_mastery, None);
        assert_eq!(spy.rewards, ["Pressure Point", "100X Cryotic"]);
        let nodes = read_syndicate_nodes(&root);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].nodes, ["Spear (Mars)", "Io (Jupiter)"]);
    }
}
