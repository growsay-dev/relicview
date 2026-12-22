//! Text for missions and chances, shared by the pages.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use relicview_core::rotations;
use relicview_core::{FarmOption, MissionOption, Refinement};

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
    let mut s = format!("{} · {} · {}", m.node, m.planet, m.game_mode);
    if let Some(r) = &m.rotation {
        s.push_str(&format!(" · Rot. {r}"));
    }
    s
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
