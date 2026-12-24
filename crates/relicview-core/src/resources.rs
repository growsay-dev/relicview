//! Where to farm crafting resources (Rubedo, Neurodes, Orokin Cell, ...).
//!
//! There are three kinds of sources, and RelicView shows the best of each:
//!
//! - **Planets.** Most resources drop from enemies and containers on certain planets
//!   (Rubedo on Earth, Lua, Phobos, ...). The drop data doesn't say which, so that's
//!   [`PLANET_RESOURCES`], a table kept by hand. Planets can't be ranked: there's no data
//!   on how often each drops. But every mission on such a planet drops it, so a mission
//!   there is the suggested place to farm it: a **Dark Sector** ([`DARK_SECTORS`]) if
//!   there is one, since those add to resource drop chance, otherwise the mission with
//!   the lowest enemy levels. Survival comes first either way (see [`farm`]).
//! - **Mission rewards**, including Sabotage caches: these have real chances per reward,
//!   so the mission (and rotation) with the highest chance of giving the resource wins.
//!   Every stack size counts ("Neurodes" and "2X Neurodes").
//! - **Enemies** that drop the resource themselves (Neural Sensors from Raptors), with
//!   their chance per kill.
//!
//! Which enemies spawn in which mission isn't in any data RelicView can use, so it
//! can't combine enemy chances with missions.

use std::cmp::{Ordering, Reverse};
use std::collections::BTreeMap;

use crate::models::{
    DarkSectorMission, EnemyDrop, PlanetMission, ResourceMission, ResourceMissionDrop,
    ResourceNeed, ResourceSpot, StackChance,
};
use crate::plan::rotation_rank;

/// A crafting resource that enemies and containers drop on certain planets.
pub struct PlanetResource {
    pub name: &'static str,
    /// "Common", "Uncommon" or "Rare": how often it drops where it drops.
    pub rarity: &'static str,
    pub planets: &'static [&'static str],
}

/// Which planets each crafting resource drops on, as listed by the Warframe wiki's
/// "Resources by planet" table (Template:ResourceList, wiki.warframe.com/w/Resources).
/// Planet names are as the drop data spells them, which calls Eris "Eris Mortem".
/// Update this when Digital Extremes adds a planet or moves a resource.
pub const PLANET_RESOURCES: &[PlanetResource] = &[
    PlanetResource {
        name: "Alloy Plate",
        rarity: "Common",
        planets: &[
            "Venus", "Phobos", "Ceres", "Jupiter", "Pluto", "Sedna", "Zariman",
        ],
    },
    PlanetResource {
        name: "Ferrite",
        rarity: "Common",
        planets: &["Mercury", "Earth", "Lua", "Neptune", "Void", "Zariman"],
    },
    PlanetResource {
        name: "Nano Spores",
        rarity: "Common",
        planets: &["Saturn", "Neptune", "Eris Mortem", "Deimos"],
    },
    PlanetResource {
        name: "Salvage",
        rarity: "Common",
        planets: &["Mars", "Jupiter", "Sedna", "Kuva Fortress"],
    },
    PlanetResource {
        name: "Circuits",
        rarity: "Uncommon",
        planets: &["Venus", "Ceres", "Kuva Fortress"],
    },
    PlanetResource {
        name: "Cryotic",
        rarity: "Uncommon",
        planets: &["Venus", "Earth", "Mars", "Europa", "Neptune", "Pluto"],
    },
    PlanetResource {
        name: "Hexenon",
        rarity: "Uncommon",
        planets: &["Jupiter"],
    },
    PlanetResource {
        name: "Plastids",
        rarity: "Uncommon",
        planets: &["Phobos", "Saturn", "Uranus", "Pluto", "Eris Mortem"],
    },
    PlanetResource {
        name: "Polymer Bundle",
        rarity: "Uncommon",
        planets: &["Mercury", "Venus", "Uranus"],
    },
    PlanetResource {
        name: "Rubedo",
        rarity: "Uncommon",
        planets: &["Earth", "Lua", "Phobos", "Europa", "Pluto", "Sedna", "Void"],
    },
    PlanetResource {
        name: "Voidgel Orb",
        rarity: "Uncommon",
        planets: &["Zariman"],
    },
    PlanetResource {
        name: "Argon Crystal",
        rarity: "Rare",
        planets: &["Void"],
    },
    PlanetResource {
        name: "Control Module",
        rarity: "Rare",
        planets: &["Neptune", "Europa", "Void"],
    },
    PlanetResource {
        name: "Gallium",
        rarity: "Rare",
        planets: &["Mars", "Uranus"],
    },
    PlanetResource {
        name: "Morphics",
        rarity: "Rare",
        planets: &["Mercury", "Mars", "Phobos", "Europa", "Pluto"],
    },
    PlanetResource {
        name: "Neural Sensors",
        rarity: "Rare",
        planets: &["Jupiter", "Kuva Fortress"],
    },
    PlanetResource {
        name: "Neurodes",
        rarity: "Rare",
        planets: &["Earth", "Lua", "Eris Mortem", "Deimos"],
    },
    PlanetResource {
        name: "Orokin Cell",
        rarity: "Rare",
        planets: &["Ceres", "Saturn", "Deimos"],
    },
    PlanetResource {
        name: "Tellurium",
        rarity: "Rare",
        planets: &["Uranus", "Kuva Fortress"],
    },
    PlanetResource {
        name: "Entrati Lanthorn",
        rarity: "Rare",
        planets: &["Zariman"],
    },
];

/// A Dark Sector node: its missions give a bonus to resource drop chance.
pub struct DarkSector {
    /// As the drop data spells it ("Eris Mortem").
    pub planet: &'static str,
    pub node: &'static str,
    /// The node's mission type, as the drop data names it.
    pub game_mode: &'static str,
    /// Bonus to resource drop chance, in percent (30 = +30%).
    pub resource_bonus: u32,
}

/// Every Dark Sector node, with its "Resource Drop Chance Bonus" from the Warframe
/// wiki's Dark Sectors page (wiki.warframe.com/w/Dark_Sector). DE's own export
/// (ExportRegions, node type 4) lists the same 26 nodes; the bonus is only on the wiki.
pub const DARK_SECTORS: &[DarkSector] = &[
    DarkSector {
        planet: "Earth",
        node: "Tikal",
        game_mode: "Excavation",
        resource_bonus: 15,
    },
    DarkSector {
        planet: "Earth",
        node: "Coba",
        game_mode: "Defense",
        resource_bonus: 15,
    },
    DarkSector {
        planet: "Venus",
        node: "Malva",
        game_mode: "Survival",
        resource_bonus: 10,
    },
    DarkSector {
        planet: "Venus",
        node: "Romula",
        game_mode: "Defense",
        resource_bonus: 10,
    },
    DarkSector {
        planet: "Mars",
        node: "Wahiba",
        game_mode: "Survival",
        resource_bonus: 20,
    },
    DarkSector {
        planet: "Mars",
        node: "Kadesh",
        game_mode: "Defense",
        resource_bonus: 20,
    },
    DarkSector {
        planet: "Phobos",
        node: "Zeugma",
        game_mode: "Survival",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Phobos",
        node: "Memphis",
        game_mode: "Defection",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Ceres",
        node: "Gabii",
        game_mode: "Survival",
        resource_bonus: 35,
    },
    DarkSector {
        planet: "Ceres",
        node: "Seimeni",
        game_mode: "Defense",
        resource_bonus: 35,
    },
    DarkSector {
        planet: "Jupiter",
        node: "Cameria",
        game_mode: "Survival",
        resource_bonus: 20,
    },
    DarkSector {
        planet: "Jupiter",
        node: "Sinai",
        game_mode: "Defense",
        resource_bonus: 20,
    },
    DarkSector {
        planet: "Europa",
        node: "Cholistan",
        game_mode: "Excavation",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Europa",
        node: "Larzac",
        game_mode: "Defense",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Saturn",
        node: "Piscinas",
        game_mode: "Survival",
        resource_bonus: 20,
    },
    DarkSector {
        planet: "Saturn",
        node: "Caracol",
        game_mode: "Defection",
        resource_bonus: 20,
    },
    DarkSector {
        planet: "Uranus",
        node: "Assur",
        game_mode: "Survival",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Uranus",
        node: "Ur",
        game_mode: "Disruption",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Neptune",
        node: "Kelashin",
        game_mode: "Survival",
        resource_bonus: 30,
    },
    DarkSector {
        planet: "Neptune",
        node: "Yursa",
        game_mode: "Defection",
        resource_bonus: 30,
    },
    DarkSector {
        planet: "Pluto",
        node: "Hieracon",
        game_mode: "Excavation",
        resource_bonus: 35,
    },
    DarkSector {
        planet: "Pluto",
        node: "Sechura",
        game_mode: "Defense",
        resource_bonus: 35,
    },
    DarkSector {
        planet: "Sedna",
        node: "Amarna",
        game_mode: "Survival",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Sedna",
        node: "Sangeru",
        game_mode: "Defense",
        resource_bonus: 25,
    },
    DarkSector {
        planet: "Eris Mortem",
        node: "Zabala",
        game_mode: "Survival",
        resource_bonus: 30,
    },
    DarkSector {
        planet: "Eris Mortem",
        node: "Akkad",
        game_mode: "Defense",
        resource_bonus: 30,
    },
];

/// The Dark Sector missions on the planets that drop `resource`, suggested one first:
/// Survival first (it lasts as long as you like, so you can farm as much as you need),
/// then the biggest resource bonus. Empty if it isn't a planet resource. `missions`
/// gives their enemy levels (see [`FarmSources::missions`]).
pub fn dark_sectors_for(resource: &str, missions: &[PlanetMission]) -> Vec<DarkSectorMission> {
    let planets = planets_with(resource);
    let mut found: Vec<&DarkSector> = DARK_SECTORS
        .iter()
        .filter(|d| planets.contains(&d.planet))
        .collect();
    // Stable sort, so equal ones stay in table order.
    found.sort_by_key(|d| (d.game_mode != SURVIVAL, Reverse(d.resource_bonus)));
    found
        .into_iter()
        .map(|d| DarkSectorMission {
            planet: d.planet.to_owned(),
            node: d.node.to_owned(),
            game_mode: d.game_mode.to_owned(),
            resource_bonus: d.resource_bonus,
            levels: missions
                .iter()
                .find(|m| m.planet == d.planet && m.node == d.node)
                .and_then(|m| m.levels),
        })
        .collect()
}

/// The other (not Dark Sector) missions on the planets that drop `resource`, suggested
/// one first: Survival first, then the lowest enemy levels, so it's the easiest place to
/// stay and farm. Missions whose levels aren't known come last.
pub fn other_missions_for(resource: &str, missions: &[PlanetMission]) -> Vec<PlanetMission> {
    let planets = planets_with(resource);
    let is_dark_sector = |m: &PlanetMission| {
        DARK_SECTORS
            .iter()
            .any(|d| d.planet == m.planet && d.node == m.node)
    };
    let mut found: Vec<PlanetMission> = missions
        .iter()
        .filter(|m| planets.contains(&m.planet.as_str()) && !is_dark_sector(m))
        .cloned()
        .collect();
    found.sort_by(|a, b| {
        let key = |m: &PlanetMission| (m.game_mode != SURVIVAL, m.levels.is_none(), m.levels);
        key(a).cmp(&key(b)).then_with(|| a.node.cmp(&b.node))
    });
    found
}

const SURVIVAL: &str = "Survival";

/// Everything [`farm`] chooses from. Each list may hold rows for other resources and
/// planets too.
pub struct FarmSources<'a> {
    /// Mission rewards that may be resources.
    pub rewards: &'a [RewardRow],
    /// Enemies' resource drops.
    pub enemies: &'a [EnemyRow],
    /// Every star chart mission (not events or Conclave), with enemy levels.
    pub missions: &'a [PlanetMission],
}

/// The planet table's entry for `resource`, if it's a planet resource.
pub fn planet_resource(resource: &str) -> Option<&'static PlanetResource> {
    PLANET_RESOURCES.iter().find(|r| r.name == resource)
}

/// The planets `resource` drops on (empty if it isn't a planet resource).
pub fn planets_with(resource: &str) -> &'static [&'static str] {
    planet_resource(resource).map_or(&[], |r| r.planets)
}

/// One mission reward row that may be a resource, e.g. "2X Neurodes" at 5.5%.
#[derive(sqlx::FromRow)]
pub struct RewardRow {
    pub item: String,
    pub planet: String,
    pub node: String,
    pub game_mode: String,
    pub rotation: Option<String>,
    /// Percent chance per reward.
    pub chance: f64,
}

/// One enemy's chance per kill of dropping an item.
#[derive(sqlx::FromRow)]
pub struct EnemyRow {
    pub enemy: String,
    pub item: String,
    pub chance: f64,
}

/// "2X Neurodes" -> (2, "Neurodes"); "Neurodes" -> (1, "Neurodes").
pub fn stack(item: &str) -> (u64, &str) {
    if let Some((count, name)) = item.split_once("X ")
        && let Ok(count) = count.parse()
    {
        return (count, name);
    }
    (1, item)
}

/// Every mission and rotation whose rewards can be `resource`, highest chance first. `rewards` may
/// hold rows for other items too.
///
/// Each mission's stack sizes are added up ("Neurodes" 15% + "2X Neurodes" 10% = 25% that
/// a reward is some Neurodes), and the expected amount per reward is worked out
/// (15% × 1 + 10% × 2 = 0.35 Neurodes).
pub fn mission_drops(resource: &str, rewards: &[RewardRow]) -> Vec<ResourceMissionDrop> {
    type MissionKey<'a> = (&'a str, &'a str, &'a str, Option<&'a str>);
    // mission -> stack size -> chance
    let mut by_mission: BTreeMap<MissionKey, BTreeMap<u64, f64>> = BTreeMap::new();
    for row in rewards {
        let (amount, name) = stack(&row.item);
        if name != resource {
            continue;
        }
        let key = (
            row.planet.as_str(),
            row.node.as_str(),
            row.game_mode.as_str(),
            row.rotation.as_deref(),
        );
        *by_mission
            .entry(key)
            .or_default()
            .entry(amount)
            .or_default() += row.chance;
    }

    let mut drops: Vec<ResourceMissionDrop> = by_mission
        .into_iter()
        .map(|((planet, node, game_mode, rotation), stacks)| {
            let stacks: Vec<StackChance> = stacks
                .into_iter()
                .map(|(amount, chance)| StackChance { amount, chance })
                .collect();
            ResourceMissionDrop {
                mission: ResourceMission {
                    planet: planet.to_owned(),
                    node: node.to_owned(),
                    game_mode: game_mode.to_owned(),
                    rotation: rotation.map(str::to_owned),
                    chance: stacks.iter().map(|s| s.chance).sum(),
                },
                expected_amount: stacks
                    .iter()
                    .map(|s| s.chance / 100.0 * s.amount as f64)
                    .sum(),
                stacks,
            }
        })
        .collect();
    drops.sort_by(|a, b| better(&a.mission, &b.mission));
    drops
}

/// Every enemy that drops `resource` itself, most likely first. `enemies` may hold rows
/// for other items too.
pub fn enemy_drops(resource: &str, enemies: &[EnemyRow]) -> Vec<EnemyDrop> {
    let mut drops: Vec<EnemyDrop> = enemies
        .iter()
        .filter(|e| e.item == resource)
        .map(|e| EnemyDrop {
            enemy: e.enemy.clone(),
            chance: e.chance,
        })
        .collect();
    drops.sort_by(|a, b| {
        b.chance
            .total_cmp(&a.chance)
            .then_with(|| a.enemy.cmp(&b.enemy))
    });
    drops
}

/// Where to farm `count` of `resource`. The suggestion is the first of these:
///
/// 1. For a planet resource, a Dark Sector on one of its planets ([`dark_sectors_for`]).
/// 2. Otherwise another mission on one of its planets ([`other_missions_for`]).
/// 3. Otherwise the mission reward most likely to give it.
///
/// The preferred one is chosen the same way among the preferred mission types.
/// `preferred_types` says whether a mission type is one of the user's preferred ones.
pub fn farm(
    resource: &str,
    count: u64,
    sources: &FarmSources,
    preferred_types: &dyn Fn(&str) -> bool,
) -> ResourceNeed {
    let dark_sectors = dark_sectors_for(resource, sources.missions);
    let other_missions = other_missions_for(resource, sources.missions);
    let rewards = mission_drops(resource, sources.rewards);
    let pick = |wanted: &dyn Fn(&str) -> bool| {
        let dark_sector = || {
            let found = dark_sectors.iter().find(|d| wanted(&d.game_mode));
            found.cloned().map(ResourceSpot::DarkSector)
        };
        let other_mission = || {
            let found = other_missions.iter().find(|m| wanted(&m.game_mode));
            found.cloned().map(ResourceSpot::Planet)
        };
        let reward = || {
            let found = rewards
                .iter()
                .map(|drop| &drop.mission)
                .find(|m| wanted(&m.game_mode));
            found.cloned().map(ResourceSpot::Reward)
        };
        dark_sector().or_else(other_mission).or_else(reward)
    };
    ResourceNeed {
        name: resource.to_owned(),
        count,
        planets: planets_with(resource)
            .iter()
            .map(|p| p.to_string())
            .collect(),
        suggested: pick(&|_| true),
        preferred: pick(preferred_types),
        enemy: enemy_drops(resource, sources.enemies).into_iter().next(),
    }
}

/// Higher chance first; on a tie, the faster rotation, then node name for stability.
fn better(a: &ResourceMission, b: &ResourceMission) -> Ordering {
    b.chance
        .total_cmp(&a.chance)
        .then_with(|| {
            rotation_rank(a.rotation.as_deref()).cmp(&rotation_rank(b.rotation.as_deref()))
        })
        .then_with(|| a.node.cmp(&b.node))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EnemyLevels;

    fn reward(
        item: &str,
        node: &str,
        game_mode: &str,
        rotation: Option<&str>,
        chance: f64,
    ) -> RewardRow {
        RewardRow {
            item: item.into(),
            planet: "Void".into(),
            node: node.into(),
            game_mode: game_mode.into(),
            rotation: rotation.map(Into::into),
            chance,
        }
    }

    #[test]
    fn stack_sizes() {
        assert_eq!(stack("2X Neurodes"), (2, "Neurodes"));
        assert_eq!(stack("200X Titanium"), (200, "Titanium"));
        assert_eq!(stack("Neurodes"), (1, "Neurodes"));
        assert_eq!(stack("Exterminate: Scaldra"), (1, "Exterminate: Scaldra"));
    }

    #[test]
    fn suggested_reward_adds_up_every_stack_size() {
        // Detonite Injector isn't a planet resource, so mission rewards decide.
        let rewards = [
            // Marduk: 15% + 10% = 25% that a reward is Detonite Injector.
            reward(
                "Detonite Injector",
                "Marduk (Caches)",
                "Caches",
                Some("B"),
                15.0,
            ),
            reward(
                "2X Detonite Injector",
                "Marduk (Caches)",
                "Caches",
                Some("B"),
                10.0,
            ),
            // Higher single row, lower total.
            reward(
                "Detonite Injector",
                "Stribog (Caches)",
                "Caches",
                Some("B"),
                20.0,
            ),
            reward("Detonite Injector", "Mot", "Survival", Some("C"), 5.0),
            reward("Rubedo", "Mot", "Survival", Some("A"), 90.0),
        ];
        let enemies = [
            EnemyRow {
                enemy: "Vem Tabook".into(),
                item: "Detonite Injector".into(),
                chance: 50.0,
            },
            EnemyRow {
                enemy: "Leekter".into(),
                item: "Detonite Injector".into(),
                chance: 25.0,
            },
        ];
        let survival = |mode: &str| mode == "Survival";
        let sources = FarmSources {
            rewards: &rewards,
            enemies: &enemies,
            missions: &[],
        };
        let need = farm("Detonite Injector", 2, &sources, &survival);
        let Some(ResourceSpot::Reward(suggested)) = need.suggested else {
            panic!("expected a mission reward, got {:?}", need.suggested);
        };
        assert_eq!(
            (suggested.node.as_str(), suggested.chance),
            ("Marduk (Caches)", 25.0)
        );
        let Some(ResourceSpot::Reward(preferred)) = need.preferred else {
            panic!("expected a mission reward, got {:?}", need.preferred);
        };
        assert_eq!(preferred.node, "Mot");
        assert_eq!(need.enemy.unwrap().enemy, "Vem Tabook");
        assert!(need.planets.is_empty());
    }

    #[test]
    fn planet_resources_suggest_a_dark_sector_survival() {
        let rewards = [reward(
            "Neurodes",
            "Naeglar (Caches)",
            "Caches",
            Some("C"),
            31.0,
        )];
        // Neurodes: Earth (Tikal, Coba: +15%), Lua, Eris Mortem (Zabala, Akkad: +30%),
        // Deimos. Survival comes first.
        let missions = [mission("Eris Mortem", "Zabala", "Survival", Some((35, 45)))];
        let order: Vec<String> = dark_sectors_for("Neurodes", &missions)
            .into_iter()
            .map(|d| d.node)
            .collect();
        assert_eq!(order, ["Zabala", "Akkad", "Tikal", "Coba"]);
        let zabala = &dark_sectors_for("Neurodes", &missions)[0];
        assert_eq!(zabala.levels, Some(EnemyLevels { min: 35, max: 45 }));

        let defense = |mode: &str| mode == "Defense";
        let sources = FarmSources {
            rewards: &rewards,
            enemies: &[],
            missions: &missions,
        };
        let need = farm("Neurodes", 2, &sources, &defense);
        let dark_sector = |spot: Option<ResourceSpot>| match spot {
            Some(ResourceSpot::DarkSector(d)) => d.node,
            other => panic!("expected a Dark Sector, got {other:?}"),
        };
        assert_eq!(dark_sector(need.suggested), "Zabala");
        assert_eq!(dark_sector(need.preferred), "Akkad");

        // Survival before the biggest bonus: Cryotic's Pluto (+35%) isn't Survival, so
        // Neptune's Kelashin (+30%, Survival) comes first.
        assert_eq!(dark_sectors_for("Cryotic", &[])[0].node, "Kelashin");
        assert!(dark_sectors_for("Argon Crystal", &[]).is_empty());
    }

    #[test]
    fn without_a_dark_sector_the_lowest_level_survival_is_suggested() {
        // Argon Crystal drops only on the Void, which has no Dark Sector.
        let missions = [
            mission("Void", "Teshub", "Exterminate", Some((10, 15))),
            mission("Void", "Mot", "Survival", Some((40, 45))),
            mission("Void", "Ani", "Survival", Some((20, 25))),
            mission("Void", "Unknown", "Survival", None),
            mission("Mars", "Wahiba", "Survival", Some((10, 20))),
        ];
        let order: Vec<String> = other_missions_for("Argon Crystal", &missions)
            .into_iter()
            .map(|m| m.node)
            .collect();
        assert_eq!(order, ["Ani", "Mot", "Unknown", "Teshub"]);

        let sources = FarmSources {
            rewards: &[],
            enemies: &[],
            missions: &missions,
        };
        let exterminate = |mode: &str| mode == "Exterminate";
        let need = farm("Argon Crystal", 1, &sources, &exterminate);
        let planet_mission = |spot: Option<ResourceSpot>| match spot {
            Some(ResourceSpot::Planet(m)) => m.node,
            other => panic!("expected a planet mission, got {other:?}"),
        };
        assert_eq!(planet_mission(need.suggested), "Ani");
        assert_eq!(planet_mission(need.preferred), "Teshub");

        // Dark Sectors aren't listed again as other missions.
        assert!(other_missions_for("Gallium", &missions).is_empty());
    }

    fn mission(
        planet: &str,
        node: &str,
        game_mode: &str,
        levels: Option<(u32, u32)>,
    ) -> PlanetMission {
        PlanetMission {
            planet: planet.into(),
            node: node.into(),
            game_mode: game_mode.into(),
            levels: levels.map(|(min, max)| EnemyLevels { min, max }),
        }
    }

    #[test]
    fn dark_sectors_are_on_known_planets() {
        let planets: std::collections::BTreeSet<&str> = PLANET_RESOURCES
            .iter()
            .flat_map(|r| r.planets.iter().copied())
            .collect();
        for d in DARK_SECTORS {
            assert!(planets.contains(d.planet), "unknown planet {}", d.planet);
        }
        assert_eq!(DARK_SECTORS.len(), 26);
    }

    #[test]
    fn mission_drops_have_stack_stats() {
        let rewards = [
            reward("Neurodes", "Marduk (Caches)", "Caches", Some("B"), 15.0),
            reward("2X Neurodes", "Marduk (Caches)", "Caches", Some("B"), 10.0),
            reward("Neurodes", "Mot", "Survival", Some("C"), 5.0),
        ];
        let drops = mission_drops("Neurodes", &rewards);
        assert_eq!(drops.len(), 2);
        let marduk = &drops[0];
        assert_eq!(marduk.mission.node, "Marduk (Caches)");
        assert_eq!(marduk.mission.chance, 25.0);
        assert!((marduk.expected_amount - 0.35).abs() < 1e-9);
        let amounts: Vec<u64> = marduk.stacks.iter().map(|s| s.amount).collect();
        assert_eq!(amounts, [1, 2]);
    }

    #[test]
    fn planet_resources_have_a_known_rarity() {
        for r in PLANET_RESOURCES {
            assert!(
                matches!(r.rarity, "Common" | "Uncommon" | "Rare"),
                "{}",
                r.name
            );
        }
        assert_eq!(planet_resource("Neurodes").unwrap().rarity, "Rare");
    }

    #[test]
    fn every_listed_resource_is_listed_once() {
        let mut names: Vec<&str> = PLANET_RESOURCES.iter().map(|r| r.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), PLANET_RESOURCES.len());
    }
}
