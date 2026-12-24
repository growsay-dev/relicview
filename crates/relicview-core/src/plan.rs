//! Works out how to farm a Prime's parts (a warframe's or a weapon's): which relics hold
//! each part and the best mission for each relic. Pure functions over rows from the
//! database, so it's easy to test.
//!
//! Scoring is "chance per mission reward": for a relic, the chance one reward is that
//! relic; for a part, that times the chance of the part when opening the relic Intact.
//! Ties go to the faster reward: no rotation (end of mission), then A, B, C.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::db::{RelicRewardRow, RelicSourceRow};
use crate::models::{
    ArsenalKind, ArsenalPlan, FarmOption, MissionOption, PartPlan, Preferences, PrimeSummary,
    Refinement, RelicDetail, RelicItem, RelicOption, RelicSummary,
};
use crate::squad::chance_for_squad;

/// Part names after "<Name> Prime ", in the order a Prime's parts are shown. Parts that
/// aren't listed come after these, alphabetically.
pub const PART_ORDER: &[&str] = &[
    "Blueprint",
    // Warframes
    "Neuroptics Blueprint",
    "Neuroptics",
    "Chassis Blueprint",
    "Chassis",
    "Systems Blueprint",
    "Systems",
    // Guns and bows
    "Barrel",
    "Receiver",
    "Stock",
    "Link",
    "Grip",
    "String",
    "Upper Limb",
    "Lower Limb",
    "Pouch",
    "Stars",
    // Melee weapons
    "Blade",
    "Blades",
    "Head",
    "Disc",
    "Handle",
    "Hilt",
    "Guard",
    "Gauntlet",
    "Boot",
    "Chain",
    "Ornament",
];

/// Sort key that puts parts in [`PART_ORDER`].
pub fn part_order_key(part: &str) -> (usize, &str) {
    let position = PART_ORDER.iter().position(|p| *p == part);
    (position.unwrap_or(PART_ORDER.len()), part)
}

/// "Volt Prime Neuroptics Blueprint" -> Some("Volt Prime") if it's a warframe part name.
/// Warframes are recognized by having a Neuroptics part (weapons and archwings don't).
pub fn warframe_from_neuroptics(item: &str) -> Option<String> {
    let (name, _) = item.split_once(" Prime Neuroptics")?;
    Some(format!("{name} Prime"))
}

/// "Braton Prime Barrel" -> Some("Braton Prime"): the Prime that an item from a relic is
/// a part of. `None` for items that aren't parts, like "Forma Blueprint".
pub fn prime_of_part(item: &str) -> Option<String> {
    let (name, part) = item.split_once(" Prime ")?;
    (!part.is_empty()).then(|| format!("{name} Prime"))
}

/// "Volt Prime Chassis Blueprint" with Prime "Volt Prime" -> Some("Chassis Blueprint").
pub fn part_label<'a>(prime: &str, item: &'a str) -> Option<&'a str> {
    let rest = item.strip_prefix(prime)?.strip_prefix(' ')?;
    (!rest.is_empty()).then_some(rest)
}

/// Where Prime Legends relics drop. Prime Legends (Update 45: Tau) permanently unvaults
/// a group of Prime warframes and their weapons, and their relics come from this
/// planet's drop tables (<https://wiki.warframe.com/w/Prime_Legends>). No API lists the
/// group, so a Prime counts as Prime Legends when every part has a relic that drops here.
/// In the December 2026 data that's exactly the ten Legends warframes (Ash, Ember, Frost,
/// Loki, Mag, Mesa, Nova, Nyx, Rhino and Volt), the 16 primary, secondary and melee
/// weapons the wiki lists with them, and Bronco Prime, whose relics drop there too.
pub const PRIME_LEGENDS_PLANET: &str = "Perita";

/// Status of each Prime in `primes`: farmable vs total parts, and Prime Legends.
///
/// - `rows` are relic contents (any refinement).
/// - `vaulted_relics` holds relics no current mission drops.
/// - `prime_legends_relics` holds relics that drop on [`PRIME_LEGENDS_PLANET`].
pub fn prime_summaries(
    primes: &BTreeMap<String, ArsenalKind>,
    rows: &[RelicRewardRow],
    vaulted_relics: &HashSet<String>,
    prime_legends_relics: &HashSet<String>,
) -> Vec<PrimeSummary> {
    primes
        .iter()
        .map(|(w, &kind)| {
            let mut parts: BTreeSet<&str> = BTreeSet::new();
            let mut farmable: BTreeSet<&str> = BTreeSet::new();
            let mut farmable_on_legends_planet: BTreeSet<&str> = BTreeSet::new();
            for r in rows {
                let Some(part) = part_label(w, &r.item) else {
                    continue;
                };
                parts.insert(part);
                if !vaulted_relics.contains(&r.relic) {
                    farmable.insert(part);
                }
                if prime_legends_relics.contains(&r.relic) {
                    farmable_on_legends_planet.insert(part);
                }
            }
            PrimeSummary {
                name: w.clone(),
                kind,
                farmable_parts: farmable.len(),
                total_parts: parts.len(),
                prime_legends: !parts.is_empty() && farmable_on_legends_planet == parts,
            }
        })
        .collect()
}

/// If `item` is a part of one of `primes` (e.g. "Volt Prime Chassis Blueprint"), return
/// that Prime.
pub fn prime_for_part<'a>(
    item: &str,
    primes: impl IntoIterator<Item = &'a String>,
) -> Option<&'a String> {
    primes.into_iter().find(|p| part_label(p, item).is_some())
}

const TIERS: [&str; 6] = ["Lith", "Meso", "Neo", "Axi", "Requiem", "Vanguard"];

/// Sort key for relic names: tier order, then letters, then the number as a number,
/// so "Lith A2" comes before "Lith A10".
fn relic_sort_key(tier: &str, name: &str) -> (usize, String, u32, String) {
    let tier_rank = TIERS.iter().position(|t| *t == tier).unwrap_or(TIERS.len());
    let code = name
        .strip_prefix(tier)
        .unwrap_or(name)
        .trim()
        .trim_end_matches(" Relic");
    let letters: String = code.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let digits: String = code[letters.len()..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let rest = code[letters.len() + digits.len()..].to_owned();
    (tier_rank, letters, digits.parse().unwrap_or(0), rest)
}

pub fn sort_relics(relics: &mut [RelicSummary]) {
    relics.sort_by_cached_key(|r| relic_sort_key(&r.tier, &r.name));
}

/// Contents of a relic and where to farm it.
pub fn relic_detail(
    relic: &str,
    tier: &str,
    rows: &[RelicRewardRow],
    sources: &[RelicSourceRow],
    prefs: &Preferences,
) -> RelicDetail {
    let mut items: BTreeMap<&str, RelicItem> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.relic == relic) {
        let entry = items.entry(&r.item).or_insert_with(|| RelicItem {
            item: r.item.clone(),
            rarity: String::new(),
            chances: [None; 4],
        });
        if let Some(refinement) = Refinement::from_name(&r.refinement) {
            let squad_chance = chance_for_squad(r.chance, prefs.chances.players());
            entry.chances[refinement.index()] = Some(squad_chance);
        }
        if r.refinement == "Intact" {
            entry.rarity = r.rarity.clone();
        }
    }
    let mut items: Vec<RelicItem> = items.into_values().collect();
    // Most common first (by Intact chance), then name.
    items.sort_by(|a, b| {
        b.chances[0]
            .unwrap_or(0.0)
            .total_cmp(&a.chances[0].unwrap_or(0.0))
            .then_with(|| a.item.cmp(&b.item))
    });

    let mut missions: Vec<MissionOption> = sources
        .iter()
        .filter(|s| s.relic == relic)
        .map(|s| MissionOption {
            planet: s.planet.clone(),
            node: s.node.clone(),
            game_mode: s.game_mode.clone(),
            rotation: s.rotation.clone(),
            relic_chance: s.chance,
        })
        .collect();
    missions.sort_by(better);

    RelicDetail {
        relic: relic.to_owned(),
        tier: tier.to_owned(),
        vaulted: missions.is_empty(),
        ideal: missions.first().cloned(),
        preferred: missions
            .iter()
            .find(|m| prefs.mission_types.contains(&m.game_mode))
            .cloned(),
        items,
        sources: missions,
        preferred_types: prefs.mission_types.iter().cloned().collect(),
        chances: prefs.chances,
    }
}

pub(crate) fn rotation_rank(rotation: Option<&str>) -> u8 {
    match rotation {
        None => 0,
        Some("A") => 1,
        Some("B") => 2,
        Some("C") => 3,
        Some(_) => 4,
    }
}

/// Higher chance first; on a tie, the faster rotation, then node name for stability.
fn better(a: &MissionOption, b: &MissionOption) -> Ordering {
    b.relic_chance
        .total_cmp(&a.relic_chance)
        .then_with(|| {
            rotation_rank(a.rotation.as_deref()).cmp(&rotation_rank(b.rotation.as_deref()))
        })
        .then_with(|| a.node.cmp(&b.node))
}

fn best_mission<'a>(sources: impl Iterator<Item = &'a MissionOption>) -> Option<MissionOption> {
    sources.min_by(|a, b| better(a, b)).cloned()
}

fn best_farm(
    relics: &[RelicOption],
    pick: impl Fn(&RelicOption) -> Option<&MissionOption>,
) -> Option<FarmOption> {
    relics
        .iter()
        .filter_map(|r| {
            let m = pick(r)?;
            Some(FarmOption {
                relic: r.relic.clone(),
                mission: m.clone(),
                part_chance: m.relic_chance * r.chance / 100.0,
            })
        })
        .max_by(|a, b| {
            a.part_chance
                .total_cmp(&b.part_chance)
                .then_with(|| better(&b.mission, &a.mission))
        })
}

pub fn build(
    prime: &str,
    kind: ArsenalKind,
    relic_rows: &[RelicRewardRow],
    sources: &[RelicSourceRow],
    prefs: &Preferences,
) -> ArsenalPlan {
    // relic name -> every mission that drops it
    let mut by_relic: BTreeMap<&str, Vec<MissionOption>> = BTreeMap::new();
    for s in sources {
        by_relic.entry(&s.relic).or_default().push(MissionOption {
            planet: s.planet.clone(),
            node: s.node.clone(),
            game_mode: s.game_mode.clone(),
            rotation: s.rotation.clone(),
            relic_chance: s.chance,
        });
    }

    // Only the rows at the chosen refinement matter: item -> relic -> that row.
    let refinement = prefs.chances.refinement;
    let players = prefs.chances.players();
    let mut by_item: BTreeMap<&str, BTreeMap<&str, &RelicRewardRow>> = BTreeMap::new();
    for r in relic_rows
        .iter()
        .filter(|r| r.refinement == refinement.name())
    {
        by_item.entry(&r.item).or_default().insert(&r.relic, r);
    }

    let mut parts: Vec<PartPlan> = by_item
        .into_iter()
        .filter_map(|(item, relics)| {
            let part = part_label(prime, item)?.to_owned();
            let mut options: Vec<RelicOption> = relics
                .into_iter()
                .map(|(relic, row)| {
                    let missions = by_relic.get(relic).map(Vec::as_slice).unwrap_or_default();
                    RelicOption {
                        relic: relic.to_owned(),
                        rarity: row.rarity.clone(),
                        chance: chance_for_squad(row.chance, players),
                        vaulted: missions.is_empty(),
                        ideal: best_mission(missions.iter()),
                        preferred: best_mission(
                            missions
                                .iter()
                                .filter(|m| prefs.mission_types.contains(&m.game_mode)),
                        ),
                    }
                })
                .collect();
            // Farmable relics first, best first; vaulted relics last.
            let score =
                |r: &RelicOption| r.ideal.as_ref().map_or(0.0, |m| m.relic_chance * r.chance);
            options.sort_by(|a, b| {
                a.vaulted
                    .cmp(&b.vaulted)
                    .then_with(|| score(b).total_cmp(&score(a)))
                    .then_with(|| b.chance.total_cmp(&a.chance))
                    .then_with(|| a.relic.cmp(&b.relic))
            });
            Some(PartPlan {
                item: item.to_owned(),
                ideal: best_farm(&options, |r| r.ideal.as_ref()),
                preferred: best_farm(&options, |r| r.preferred.as_ref()),
                part,
                // The recipes say if it takes more than one; the service adds that.
                needed: 1,
                relics: options,
                // Prime parts come from relics only.
                drops: Vec::new(),
                best_drop: None,
                preferred_drop: None,
                recipe: None, // added by the service, which has the recipes
            })
        })
        .collect();
    parts.sort_by(|a, b| part_order_key(&a.part).cmp(&part_order_key(&b.part)));

    ArsenalPlan {
        name: prime.to_owned(),
        kind,
        from_relics: true,
        parts,
        // Added with the recipes, by the service.
        total_recipe: None,
        preferred_types: prefs.mission_types.iter().cloned().collect(),
        chances: prefs.chances,
        market_price: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ChanceSettings;

    fn reward(
        relic: &str,
        refinement: &str,
        item: &str,
        rarity: &str,
        chance: f64,
    ) -> RelicRewardRow {
        RelicRewardRow {
            relic: relic.into(),
            refinement: refinement.into(),
            item: item.into(),
            rarity: rarity.into(),
            chance,
        }
    }

    fn source(
        relic: &str,
        node: &str,
        mode: &str,
        rotation: Option<&str>,
        chance: f64,
    ) -> RelicSourceRow {
        RelicSourceRow {
            relic: relic.into(),
            planet: "Void".into(),
            node: node.into(),
            game_mode: mode.into(),
            rotation: rotation.map(Into::into),
            chance,
        }
    }

    #[test]
    fn names() {
        assert_eq!(
            warframe_from_neuroptics("Volt Prime Neuroptics Blueprint").as_deref(),
            Some("Volt Prime")
        );
        assert_eq!(warframe_from_neuroptics("Braton Prime Stock"), None);
        assert_eq!(
            part_label("Volt Prime", "Volt Prime Chassis Blueprint"),
            Some("Chassis Blueprint")
        );
        assert_eq!(
            part_label("Braton Prime", "Braton Prime Barrel"),
            Some("Barrel")
        );
        assert_eq!(part_label("Bronco Prime", "Akbronco Prime Link"), None);
        assert_eq!(part_label("Volt Prime", "Volt Prime"), None);
        assert_eq!(
            prime_of_part("Silva & Aegis Prime Guard").as_deref(),
            Some("Silva & Aegis Prime")
        );
        assert_eq!(prime_of_part("Forma Blueprint"), None);
    }

    #[test]
    fn parts_are_shown_in_a_fixed_order() {
        let mut parts = vec!["Stock", "Blueprint", "Zzz", "Barrel", "Receiver"];
        parts.sort_by_key(|p| part_order_key(p));
        assert_eq!(parts, ["Blueprint", "Barrel", "Receiver", "Stock", "Zzz"]);
    }

    #[test]
    fn picks_ideal_and_preferred() {
        let neuro = "Volt Prime Neuroptics Blueprint";
        let rows = [
            reward("Lith V1 Relic", "Intact", neuro, "Rare", 2.0),
            reward("Lith V1 Relic", "Radiant", neuro, "Rare", 10.0),
            reward("Meso V2 Relic", "Intact", neuro, "Common", 25.33),
            reward("Axi V3 Relic", "Intact", neuro, "Uncommon", 11.0),
            reward(
                "Meso V2 Relic",
                "Intact",
                "Volt Prime Systems Blueprint",
                "Uncommon",
                11.0,
            ),
            reward(
                "Meso V2 Relic",
                "Intact",
                "Braton Prime Stock",
                "Common",
                25.33,
            ),
        ];
        let sources = [
            source("Lith V1 Relic", "Hepit", "Capture", None, 20.0),
            source("Meso V2 Relic", "Ani", "Survival", Some("C"), 10.0),
            source("Meso V2 Relic", "Ukko", "Capture", None, 5.0),
            // Axi V3 has no source: vaulted
        ];
        let prefs = Preferences {
            mission_types: ["Capture".to_string()].into(),
            chances: ChanceSettings {
                squad_size: 1, // the assertions below use single-relic chances
                refinement: Refinement::Intact,
            },
            ..Default::default()
        };
        let plan = build("Volt Prime", ArsenalKind::Warframe, &rows, &sources, &prefs);

        let parts: Vec<_> = plan.parts.iter().map(|p| p.part.as_str()).collect();
        assert_eq!(parts, ["Neuroptics Blueprint", "Systems Blueprint"]);

        let p = &plan.parts[0];
        // Meso V2: 10% × 25.33% = 2.533% beats Lith V1: 20% × 2% = 0.4%.
        let ideal = p.ideal.as_ref().unwrap();
        assert_eq!(
            (ideal.relic.as_str(), ideal.mission.node.as_str()),
            ("Meso V2 Relic", "Ani")
        );
        assert!((ideal.part_chance - 2.533).abs() < 1e-9);
        // Preferred (Capture only): Meso V2 at Ukko, 5% × 25.33% = 1.2665%.
        let preferred = p.preferred.as_ref().unwrap();
        assert_eq!(preferred.mission.node, "Ukko");

        assert_eq!(p.relics.last().unwrap().relic, "Axi V3 Relic");
        assert!(p.relics.last().unwrap().vaulted);
        let lith = p
            .relics
            .iter()
            .find(|r| r.relic == "Lith V1 Relic")
            .unwrap();
        assert_eq!(lith.chance, 2.0);

        // At Radiant, only relics with a Radiant table count, at their Radiant chance.
        let radiant = Preferences {
            chances: ChanceSettings {
                squad_size: 1,
                refinement: Refinement::Radiant,
            },
            ..prefs.clone()
        };
        let plan = build(
            "Volt Prime",
            ArsenalKind::Warframe,
            &rows,
            &sources,
            &radiant,
        );
        let lith = &plan.parts[0].relics[0];
        assert_eq!((lith.relic.as_str(), lith.chance), ("Lith V1 Relic", 10.0));
        assert_eq!(plan.chances.refinement, Refinement::Radiant);
    }

    #[test]
    fn relic_sorting_is_natural() {
        let mk = |tier: &str, name: &str| RelicSummary {
            name: name.into(),
            tier: tier.into(),
            vaulted: false,
            prime_legends: false,
        };
        let mut v = vec![
            mk("Axi", "Axi A1 Relic"),
            mk("Lith", "Lith A10 Relic"),
            mk("Lith", "Lith A2 Relic"),
            mk("Meso", "Meso B1 Relic"),
            mk("Lith", "Lith B1 Relic"),
        ];
        sort_relics(&mut v);
        let names: Vec<_> = v.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Lith A2 Relic",
                "Lith A10 Relic",
                "Lith B1 Relic",
                "Meso B1 Relic",
                "Axi A1 Relic"
            ]
        );
    }

    #[test]
    fn relic_detail_contents_and_sources() {
        let rows = [
            reward(
                "Axi V3 Relic",
                "Intact",
                "Volt Prime Blueprint",
                "Rare",
                2.0,
            ),
            reward(
                "Axi V3 Relic",
                "Radiant",
                "Volt Prime Blueprint",
                "Rare",
                10.0,
            ),
            reward("Axi V3 Relic", "Intact", "Forma Blueprint", "Common", 25.33),
        ];
        let sources = [
            source("Axi V3 Relic", "Ani", "Survival", Some("C"), 20.0),
            source("Axi V3 Relic", "Hepit", "Capture", None, 5.0),
        ];
        let prefs = Preferences {
            mission_types: ["Capture".to_string()].into(),
            chances: ChanceSettings {
                squad_size: 1, // the assertions below use single-relic chances
                refinement: Refinement::Intact,
            },
            ..Default::default()
        };
        let d = relic_detail("Axi V3 Relic", "Axi", &rows, &sources, &prefs);
        assert!(!d.vaulted);
        assert_eq!(d.items[0].item, "Forma Blueprint", "most common first");
        assert_eq!(d.items[1].chances, [Some(2.0), None, None, Some(10.0)]);
        assert_eq!(d.ideal.unwrap().node, "Ani");
        assert_eq!(d.preferred.unwrap().node, "Hepit");
        assert_eq!(d.sources.len(), 2);

        let primes = vec!["Volt Prime".to_string()];
        assert_eq!(
            prime_for_part("Volt Prime Blueprint", &primes),
            Some(&primes[0])
        );
        assert_eq!(prime_for_part("Forma Blueprint", &primes), None);
    }

    #[test]
    fn warframe_vaulted_when_any_part_unfarmable() {
        let rows = [
            reward(
                "Lith V1 Relic",
                "Intact",
                "Volt Prime Blueprint",
                "Rare",
                2.0,
            ),
            reward(
                "Axi V2 Relic",
                "Intact",
                "Volt Prime Chassis Blueprint",
                "Rare",
                2.0,
            ),
            reward(
                "Lith V1 Relic",
                "Intact",
                "Mag Prime Blueprint",
                "Rare",
                2.0,
            ),
        ];
        let vaulted: HashSet<String> = ["Axi V2 Relic".to_string()].into();
        let names = BTreeMap::from([
            ("Mag Prime".to_string(), ArsenalKind::Warframe),
            ("Volt Prime".to_string(), ArsenalKind::Warframe),
        ]);
        let s = prime_summaries(&names, &rows, &vaulted, &HashSet::new());
        assert_eq!(
            (s[0].farmable_parts, s[0].total_parts, s[0].vaulted()),
            (1, 1, false)
        );
        assert_eq!(
            (s[1].farmable_parts, s[1].total_parts, s[1].vaulted()),
            (1, 2, true)
        );
    }

    #[test]
    fn tie_goes_to_faster_rotation() {
        let rows = [reward(
            "Lith V1 Relic",
            "Intact",
            "Volt Prime Blueprint",
            "Rare",
            2.0,
        )];
        let sources = [
            source("Lith V1 Relic", "Slow", "Survival", Some("C"), 10.0),
            source("Lith V1 Relic", "Fast", "Survival", Some("A"), 10.0),
        ];
        let solo = Preferences {
            chances: ChanceSettings {
                squad_size: 1,
                refinement: Refinement::Intact,
            },
            ..Default::default()
        };
        let plan = build("Volt Prime", ArsenalKind::Warframe, &rows, &sources, &solo);
        let p = &plan.parts[0];
        assert_eq!(p.ideal.as_ref().unwrap().mission.node, "Fast");
        assert!(p.preferred.is_none(), "no preferred types set");
    }

    #[test]
    fn relic_chances_are_for_the_whole_squad() {
        let rows = vec![reward(
            "Axi V3 Relic",
            "Radiant",
            "Volt Prime Blueprint",
            "Rare",
            10.0,
        )];
        let squad_of_four = Preferences::default();
        let d = relic_detail("Axi V3 Relic", "Axi", &rows, &[], &squad_of_four);
        assert_eq!(d.chances.squad_size, 4);
        let radiant = d.items[0].chances[3].unwrap();
        assert!(
            (radiant - 34.39).abs() < 1e-9,
            "1 - 0.9^4 = 34.39%, got {radiant}"
        );
    }

    #[test]
    fn prime_legends_needs_every_part_on_the_legends_planet() {
        let rows = [
            reward(
                "Lith V1 Relic",
                "Intact",
                "Volt Prime Blueprint",
                "Rare",
                2.0,
            ),
            reward(
                "Lith V1 Relic",
                "Intact",
                "Mag Prime Blueprint",
                "Rare",
                2.0,
            ),
            reward(
                "Axi M1 Relic",
                "Intact",
                "Mag Prime Systems Blueprint",
                "Rare",
                2.0,
            ),
        ];
        // Lith V1 drops on Perita; Axi M1 doesn't.
        let legends_relics: HashSet<String> = ["Lith V1 Relic".to_string()].into();
        let names = BTreeMap::from([
            ("Mag Prime".to_string(), ArsenalKind::Warframe),
            ("Volt Prime".to_string(), ArsenalKind::Warframe),
        ]);
        let s = prime_summaries(&names, &rows, &HashSet::new(), &legends_relics);
        assert!(!s[0].prime_legends, "Mag Prime's Systems aren't on Perita");
        assert!(
            s[1].prime_legends,
            "all of Volt Prime's parts are on Perita"
        );
    }
}
