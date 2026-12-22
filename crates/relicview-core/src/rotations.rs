//! What a player has to do to get a reward from each rotation (A, B, C) of each mission
//! type. The drop tables only say *what* each rotation drops; these rules come from the
//! Warframe wiki (each entry links its source). Where the wiki doesn't say, the entry is
//! marked undocumented rather than guessed.

/// How a mission type hands out its rotation rewards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotations {
    /// One reward for completing the mission (no rotations).
    EndOfMission,
    /// A reward every `every` `unit` (e.g. 5 minutes), rotations repeating A, A, B, C.
    Aabc { every: u32, unit: &'static str },
    /// Each rotation has its own condition.
    Fixed {
        a: &'static str,
        b: &'static str,
        c: &'static str,
    },
    /// The drop tables list rotations, but the wiki doesn't say what decides them.
    Undocumented,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeRules {
    /// Mission type as the drop tables spell it, e.g. "Survival".
    pub mode: &'static str,
    /// One-line description of how rewards are earned.
    pub summary: &'static str,
    pub rotations: Rotations,
    /// Extra conditions worth knowing (Arbitration differences, what doesn't count, ...).
    pub notes: &'static [&'static str],
    /// Wiki page the rules come from.
    pub source: &'static str,
}

const WIKI: &str = "https://wiki.warframe.com/w/";

macro_rules! wiki {
    ($page:literal) => {
        concat!("https://wiki.warframe.com/w/", $page)
    };
}

/// Every mission type that drops relics (plus Rescue), alphabetically.
pub static MODES: &[ModeRules] = &[
    ModeRules {
        mode: "Alchemy",
        summary: "A reward for each crucible completed.",
        rotations: Rotations::Aabc {
            every: 1,
            unit: "crucibles",
        },
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Ascension",
        summary: "A single reward for completing the mission.",
        rotations: Rotations::EndOfMission,
        notes: &[],
        source: wiki!("Ascension"),
    },
    ModeRules {
        mode: "Assassination",
        summary: "A reward for killing the boss.",
        rotations: Rotations::Undocumented,
        notes: &["Some nodes list A and B tables; the wiki doesn't say what decides between them."],
        source: wiki!("Assassination"),
    },
    ModeRules {
        mode: "Caches",
        summary: "Hidden resource caches in Sabotage (and some Exterminate) missions.",
        rotations: Rotations::Fixed {
            a: "find the 1st cache",
            b: "find the 2nd cache",
            c: "find the 3rd cache",
        },
        notes: &["Cache rewards are given when the mission is completed."],
        source: wiki!("Sabotage"),
    },
    ModeRules {
        mode: "Capture",
        summary: "A single reward for capturing the target.",
        rotations: Rotations::EndOfMission,
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Convoy",
        summary: "A reward each time the Glaive Hauler reaches the end of its path.",
        rotations: Rotations::Aabc {
            every: 1,
            unit: "Glaive Hauler runs",
        },
        notes: &[],
        source: wiki!("Convoy"),
    },
    ModeRules {
        mode: "Defection",
        summary: "A reward for every 2 squads escorted to extraction.",
        rotations: Rotations::Aabc {
            every: 2,
            unit: "squads escorted",
        },
        notes: &["Arbitration: A after 2 and 4 squads, B after 6 and 8, C from 10 on."],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Defense",
        summary: "A reward after every 3 waves.",
        rotations: Rotations::Aabc {
            every: 3,
            unit: "waves",
        },
        notes: &["Arbitration: A after waves 3 and 6, B after 9 and 12, C from 15 on."],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Disruption",
        summary: "A reward each round; the rotation depends on the round and how many of the \
                  4 conduits you defend.",
        rotations: Rotations::Fixed {
            a: "round 1 with 1-3 conduits defended, round 2 with 1-2, or round 3 with 1",
            b: "round 1 with all 4 conduits, round 2 with 3-4, round 3 with 2-3, or round 4 \
                onward with 1-2",
            c: "round 3 with all 4 conduits, or round 4 onward with 3-4",
        },
        notes: &["Arbitration uses the same table."],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Excavation",
        summary: "A reward for each excavator that finishes digging.",
        rotations: Rotations::Aabc {
            every: 1,
            unit: "excavators",
        },
        notes: &[
            "Excavators destroyed before they finish don't count.",
            "Arbitration: a reward every 2 excavators (A after 2 and 4, B after 6 and 8, C \
             from 10 on).",
        ],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Exterminate",
        summary: "A single reward for killing all enemies.",
        rotations: Rotations::EndOfMission,
        notes: &["Any hidden caches are listed separately, under Caches."],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Infested Salvage",
        summary: "A reward for each manifest decoded.",
        rotations: Rotations::Aabc {
            every: 1,
            unit: "manifests decoded",
        },
        notes: &["Arbitration: A after 1 and 2, B after 3 and 4, C from 5 on."],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Interception",
        summary: "A reward for each round (each message decoded).",
        rotations: Rotations::Aabc {
            every: 1,
            unit: "rounds",
        },
        notes: &["Arbitration: A after rounds 1 and 2, B after 3 and 4, C from 5 on."],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Legacyte Harvest",
        summary: "A reward for each Legacyte captured.",
        rotations: Rotations::Aabc {
            every: 1,
            unit: "Legacytes captured",
        },
        notes: &[],
        source: wiki!("Legacyte_Harvest"),
    },
    ModeRules {
        mode: "Mayhem",
        summary: "A reward for every 100,000 Bits of goods destroyed.",
        rotations: Rotations::Fixed {
            a: "the 1st and 2nd 100,000 Bits destroyed (then the 5th and 6th, and so on)",
            b: "the 3rd 100,000 Bits destroyed (then the 7th, and so on)",
            c: "the 4th 100,000 Bits destroyed (then the 8th, and so on)",
        },
        notes: &[
            "Rewards repeat A, A, B, C.",
            "On extraction you get the current reward plus those from earlier rotations.",
        ],
        source: wiki!("Mayhem"),
    },
    ModeRules {
        mode: "Mobile Defense",
        summary: "A single reward for completing the mission.",
        rotations: Rotations::EndOfMission,
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Pursuit",
        summary: "A single reward for completing the mission (Archwing).",
        rotations: Rotations::EndOfMission,
        notes: &[],
        source: wiki!("Pursuit"),
    },
    ModeRules {
        mode: "Racket",
        summary: "A reward for every 2 groups of Kin helped.",
        rotations: Rotations::Aabc {
            every: 2,
            unit: "groups of Kin helped",
        },
        notes: &[],
        source: wiki!("Racket"),
    },
    ModeRules {
        mode: "Rescue",
        summary: "One reward, chosen by how the hostage was rescued.",
        rotations: Rotations::Fixed {
            a: "rescue the hostage after setting off alarms",
            b: "rescue the hostage without alarms, or rescue them and kill every Warden",
            c: "rescue the hostage without alarms and kill every Warden",
        },
        notes: &["On Infested ships the Warden condition counts as met automatically."],
        source: wiki!("Rescue"),
    },
    ModeRules {
        mode: "Rush",
        summary: "A reward for each transport ship destroyed (Archwing).",
        rotations: Rotations::Fixed {
            a: "destroy the 1st transport ship",
            b: "destroy the 2nd transport ship",
            c: "destroy the 3rd transport ship",
        },
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Sabotage",
        summary: "A single reward for completing the mission.",
        rotations: Rotations::EndOfMission,
        notes: &["Hidden caches are listed separately, under Caches."],
        source: wiki!("Sabotage"),
    },
    ModeRules {
        mode: "Sanctuary Onslaught",
        summary: "A reward for every 2 zones cleared.",
        rotations: Rotations::Aabc {
            every: 2,
            unit: "zones cleared",
        },
        notes: &["Rewards are paid out when the mission ends."],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Shrine Defense",
        summary: "A single reward for completing the mission.",
        rotations: Rotations::EndOfMission,
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Skirmish",
        summary: "A reward for completing all objectives (Railjack).",
        rotations: Rotations::Undocumented,
        notes: &[
            "Some nodes list A, B and C tables; the wiki doesn't say what decides between them.",
        ],
        source: wiki!("Skirmish"),
    },
    ModeRules {
        mode: "Spy",
        summary: "A reward for each data vault hacked.",
        rotations: Rotations::Fixed {
            a: "hack your 1st vault",
            b: "hack your 2nd vault",
            c: "hack your 3rd vault",
        },
        notes: &[
            "Only the number of vaults hacked counts, not which vault or in what order.",
            "Setting off alarms doesn't cost you the reward (only bonus Affinity).",
        ],
        source: wiki!("Spy"),
    },
    ModeRules {
        mode: "Survival",
        summary: "A reward every 5 minutes survived.",
        rotations: Rotations::Aabc {
            every: 5,
            unit: "minutes",
        },
        notes: &[
            "You can extract after the first 5 minutes; rewards are kept only if the mission \
             succeeds.",
            "Arbitration: A at 5 and 10 minutes, B at 15 and 20, C from 25 on.",
        ],
        source: wiki!("Survival"),
    },
    ModeRules {
        mode: "The Circuit",
        summary: "Duviri's endless mode.",
        rotations: Rotations::Undocumented,
        notes: &["The wiki doesn't say what decides the A, B and C tables."],
        source: wiki!("The_Circuit"),
    },
    ModeRules {
        mode: "The Perita Rebellion",
        summary: "A 12-minute mission against a chosen boss.",
        rotations: Rotations::Fixed {
            a: "complete 3 Orders (then every 3 more)",
            b: "complete an Order (each one; the table depends on the boss)",
            c: "complete the mission",
        },
        notes: &[],
        source: wiki!("The_Perita_Rebellion"),
    },
    ModeRules {
        mode: "Void Armageddon",
        summary: "A reward every 3 waves (with a Void Angel kill).",
        rotations: Rotations::Aabc {
            every: 3,
            unit: "waves",
        },
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Void Cascade",
        summary: "A reward for every 4 Exolizers retired.",
        rotations: Rotations::Aabc {
            every: 4,
            unit: "Exolizers",
        },
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
    ModeRules {
        mode: "Void Flood",
        summary: "A reward for every 3 Void Ruptures sealed (with a Thrax kill).",
        rotations: Rotations::Aabc {
            every: 3,
            unit: "Void Ruptures sealed",
        },
        notes: &[],
        source: wiki!("Mission_Rewards"),
    },
];

/// The wiki's general page on mission rewards.
pub fn rewards_page() -> String {
    format!("{WIKI}Mission_Rewards")
}

/// Rules for a mission type, as the drop tables spell it ("Survival").
pub fn rules_for(mode: &str) -> Option<&'static ModeRules> {
    MODES.iter().find(|m| m.mode == mode)
}

impl ModeRules {
    /// What earns a reward from `rotation` ("A"/"B"/"C"; `None` = end of mission), as a
    /// phrase like "at 5 and 10 minutes (then 25 and 30, and so on)". `None` if unknown.
    pub fn condition(&self, rotation: Option<&str>) -> Option<String> {
        let Some(rotation) = rotation else {
            return Some("complete the mission".to_owned());
        };
        match self.rotations {
            Rotations::EndOfMission | Rotations::Undocumented => None,
            Rotations::Aabc { every: n, unit } => {
                let at = if unit == "minutes" { "at" } else { "after" };
                Some(match rotation {
                    "A" => format!(
                        "{at} {} and {} {unit} (then {} and {}, and so on)",
                        n,
                        2 * n,
                        5 * n,
                        6 * n
                    ),
                    "B" => format!("{at} {} {unit} (then {}, and so on)", 3 * n, 7 * n),
                    "C" => format!("{at} {} {unit} (then {}, and so on)", 4 * n, 8 * n),
                    _ => return None,
                })
            }
            Rotations::Fixed { a, b, c } => match rotation {
                "A" => Some(a.to_owned()),
                "B" => Some(b.to_owned()),
                "C" => Some(c.to_owned()),
                _ => None,
            },
        }
    }

    /// Whether rewards repeat in an A, A, B, C cycle.
    pub fn is_aabc(&self) -> bool {
        matches!(self.rotations, Rotations::Aabc { .. })
    }
}

/// Tooltip text for a reward from `rotation` of `mode`, e.g.
/// "Survival, rotation A: at 5 and 10 minutes (then 25 and 30, and so on)."
pub fn describe(mode: &str, rotation: Option<&str>) -> Option<String> {
    let rules = rules_for(mode)?;
    let which = match rotation {
        Some(r) => format!("{mode}, rotation {r}"),
        None => format!("{mode}, end of mission"),
    };
    Some(match rules.condition(rotation) {
        Some(c) => format!("{which}: {c}."),
        None => format!("{which}: the wiki doesn't say what decides this rotation."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aabc_text() {
        let s = rules_for("Survival").unwrap();
        assert_eq!(
            s.condition(Some("A")).unwrap(),
            "at 5 and 10 minutes (then 25 and 30, and so on)"
        );
        assert_eq!(
            s.condition(Some("C")).unwrap(),
            "at 20 minutes (then 40, and so on)"
        );
        let d = rules_for("Defense").unwrap();
        assert_eq!(
            d.condition(Some("B")).unwrap(),
            "after 9 waves (then 21, and so on)"
        );
        assert_eq!(
            describe("Spy", Some("C")).unwrap(),
            "Spy, rotation C: hack your 3rd vault."
        );
        assert_eq!(
            describe("Capture", None).unwrap(),
            "Capture, end of mission: complete the mission."
        );
        assert!(
            describe("Skirmish", Some("B"))
                .unwrap()
                .contains("doesn't say")
        );
        assert_eq!(describe("Not a mode", None), None);
    }

    #[test]
    fn modes_sorted_and_unique() {
        let names: Vec<_> = MODES.iter().map(|m| m.mode).collect();
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(names, sorted);
        assert!(MODES.iter().all(|m| m.source.starts_with(WIKI)));
    }
}
