//! Text for missions, drops and chances, shared by the app and the command line, e.g.
//! "Hepit · Void · Capture · Rot. C" or "22.56% per reward".

use crate::models::{
    DarkSectorMission, DropSource, EnemyLevels, MissionOption, PartDrop, PlanetMission,
    ResourceMission,
};

/// "22.56%" or, from 10% up, "38.7%".
pub fn percent(p: f64) -> String {
    if p >= 10.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.2}%")
    }
}

/// "Hepit · Void · Capture" or "Ani · Void · Survival · Rot. C".
pub fn mission(m: &MissionOption) -> String {
    place(&m.node, &m.planet, &m.game_mode, m.rotation.as_deref())
}

/// The same for a mission that rewards a resource.
pub fn resource_mission(m: &ResourceMission) -> String {
    place(&m.node, &m.planet, &m.game_mode, m.rotation.as_deref())
}

/// "Ani · Void · Survival".
pub fn planet_mission(m: &PlanetMission) -> String {
    place(&m.node, &m.planet, &m.game_mode, None)
}

/// "level 20–25", or "level unknown" if DE's export doesn't list the mission.
pub fn levels(levels: Option<EnemyLevels>) -> String {
    match levels {
        Some(l) => format!("level {}–{}", l.min, l.max),
        None => "level unknown".to_owned(),
    }
}

/// "Zabala · Eris Mortem · Dark Sector Survival".
pub fn dark_sector(d: &DarkSectorMission) -> String {
    let mode = format!("Dark Sector {}", d.game_mode);
    place(&d.node, &d.planet, &mode, None)
}

fn place(node: &str, planet: &str, game_mode: &str, rotation: Option<&str>) -> String {
    let mut s = format!("{node} · {planet} · {game_mode}");
    if let Some(r) = rotation {
        s.push_str(&format!(" · Rot. {r}"));
    }
    s
}

/// Where a non-Prime's part drops: "Tolstoj · Mercury · Assassination", "Level 30 - 40
/// Orb Vallis Bounty · Rot. A · Final Stage", "Exploiter Orb", ...
pub fn drop_source(source: &DropSource) -> String {
    let with_rotation = |name: &str, rotation: &Option<String>| match rotation {
        Some(r) => format!("{name} · Rot. {r}"),
        None => name.to_owned(),
    };
    match source {
        DropSource::Mission {
            planet,
            node,
            game_mode,
            rotation,
        } => place(node, planet, game_mode, rotation.as_deref()),
        DropSource::Bounty {
            bounty,
            rotation,
            stage,
        } => {
            let bounty = with_rotation(bounty, rotation);
            match stage {
                Some(stage) => format!("{bounty} · {stage}"),
                None => bounty,
            }
        }
        DropSource::Enemy { enemy } => enemy.clone(),
        DropSource::Key { key, rotation } => with_rotation(key, rotation),
        DropSource::Special { mission, rotation } => with_rotation(mission, rotation),
        DropSource::Sortie => "Sortie".to_owned(),
    }
}

/// What kind of place a [`DropSource`] is: "Mission", "Bounty", "Enemy", ...
pub fn drop_source_kind(source: &DropSource) -> &'static str {
    match source {
        DropSource::Mission { .. } => "Mission",
        DropSource::Bounty { .. } => "Bounty",
        DropSource::Enemy { .. } => "Enemy",
        DropSource::Key { .. } => "Key mission",
        DropSource::Special { .. } => "Special mission",
        DropSource::Sortie => "Sortie",
    }
}

/// What a chance from `source` is out of: "per kill" for an enemy, "per reward"
/// otherwise.
pub fn chance_unit(source: &DropSource) -> &'static str {
    match source {
        DropSource::Enemy { .. } => "per kill",
        _ => "per reward",
    }
}

/// "22.56% per reward", or "38.7% per kill" for an enemy.
pub fn drop_chance(drop: &PartDrop) -> String {
    format!("{} {}", percent(drop.chance), chance_unit(&drop.source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percents_have_two_significant_decimals() {
        assert_eq!(percent(2.256), "2.26%");
        assert_eq!(percent(38.72), "38.7%");
    }

    #[test]
    fn missions_and_drops_are_described() {
        let source = DropSource::Mission {
            planet: "Void".into(),
            node: "Ani".into(),
            game_mode: "Survival".into(),
            rotation: Some("C".into()),
        };
        assert_eq!(drop_source(&source), "Ani · Void · Survival · Rot. C");
        let enemy = PartDrop {
            source: DropSource::Enemy {
                enemy: "Exploiter Orb".into(),
            },
            chance: 38.72,
        };
        assert_eq!(drop_chance(&enemy), "38.7% per kill");
        assert_eq!(drop_source_kind(&enemy.source), "Enemy");
        assert_eq!(levels(None), "level unknown");
    }
}
