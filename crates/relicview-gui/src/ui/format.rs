//! Text for missions and chances, shared by the pages.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use relicview_core::rotations;
use relicview_core::{
    DarkSectorMission, DropSource, EnemyLevels, FarmOption, MissionOption, PartDrop, PlanetMission,
    Refinement, ResourceMission,
};

/// What it takes to get this rotation's reward in this mission type, for tooltips.
pub fn rotation_hint(game_mode: &str, rotation: Option<&str>) -> String {
    rotations::describe(game_mode, rotation).unwrap_or_else(|| match rotation {
        Some(r) => format!("{game_mode}, rotation {r}: no details for this mission type."),
        None => format!("{game_mode}: one reward for completing the mission."),
    })
}

pub fn mission_hint(m: &MissionOption) -> String {
    rotation_hint(&m.game_mode, m.rotation.as_deref())
}

/// In the user's time zone, e.g. "Thu Jan 7, 12:20".
pub fn local_time(t: Timestamp) -> String {
    t.to_zoned_datetime(TimeZone::system())
        .strftime("%a %b %-d, %H:%M")
        .to_string()
}

/// Clock time in the user's time zone, e.g. "21:01".
pub fn local_clock(t: Timestamp) -> String {
    t.to_zoned_datetime(TimeZone::system())
        .strftime("%H:%M")
        .to_string()
}

/// Time left from `now` until `until`, to the two largest units: "3d 20h", "2h 05m",
/// "44m 12s", "9s". "now" once it's reached.
pub fn countdown(now: Timestamp, until: Timestamp) -> String {
    let secs = until.duration_since(now).as_secs();
    if secs <= 0 {
        return "now".to_owned();
    }
    let (days, hours, minutes, seconds) =
        (secs / 86_400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}s")
    }
}

/// Calendar date in the user's time zone, e.g. "2026-11-26".
pub fn local_date(t: Timestamp) -> String {
    t.to_zoned_datetime(TimeZone::system())
        .strftime("%Y-%m-%d")
        .to_string()
}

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

/// "22.56% per reward", or "38.72% per kill" for an enemy.
pub fn drop_chance(drop: &PartDrop) -> String {
    let per = match drop.source {
        DropSource::Enemy { .. } => "per kill",
        _ => "per reward",
    };
    format!("{} {per}", percent(drop.chance))
}

/// A count with thousands separators: 15000 -> "15,000".
pub fn count(n: u64) -> String {
    relicview_core::numbers::with_thousands_separators(n)
}

/// How a farm's "per reward" chance is made up, plus what earns the mission's rotation.
/// `part_chance` is the part's chance from the relic at `refinement`.
pub fn farm_tooltip(f: &FarmOption, part_chance: Option<f64>, refinement: Refinement) -> String {
    let part = part_chance
        .map(|c| format!(" × {} part chance ({refinement})", percent(c)))
        .unwrap_or_default();
    format!(
        "Per mission reward: {} chance of {}{part} = {}\n\n{}",
        percent(f.mission.relic_chance),
        f.relic,
        percent(f.part_chance),
        mission_hint(&f.mission)
    )
}

#[cfg(test)]
mod countdown_tests {
    use super::countdown;
    use jiff::{SignedDuration, Timestamp};

    #[test]
    fn countdowns_show_the_two_largest_units() {
        let now = Timestamp::UNIX_EPOCH;
        let after = |secs: i64| now + SignedDuration::from_secs(secs);
        assert_eq!(countdown(now, after(3 * 86_400 + 20 * 3600 + 59)), "3d 20h");
        assert_eq!(countdown(now, after(2 * 3600 + 5 * 60 + 30)), "2h 05m");
        assert_eq!(countdown(now, after(44 * 60 + 2)), "44m 02s");
        assert_eq!(countdown(now, after(9)), "9s");
        assert_eq!(countdown(now, after(-5)), "now");
    }
}
