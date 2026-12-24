//! Text for missions, chances and times, shared by the pages. The text the command line
//! shows too comes from [`relicview_core::shared_lib::describe`].

use jiff::Timestamp;
use jiff::tz::TimeZone;
use relicview_core::rotations;
use relicview_core::{FarmOption, MissionOption, Refinement};

pub use relicview_core::shared_lib::describe::{
    dark_sector, drop_chance, drop_source, drop_source_kind, levels, mission, percent,
    planet_mission, resource_mission,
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

/// A count with thousands separators: 15000 -> "15,000".
pub fn count(n: u64) -> String {
    relicview_core::shared_lib::numbers::with_thousands_separators(n)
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
