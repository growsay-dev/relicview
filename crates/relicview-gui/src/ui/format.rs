//! Text for missions and chances, shared by the pages.

use relicview_core::{FarmOption, MissionOption};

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

pub fn farm_tooltip(f: &FarmOption, chance_intact: Option<f64>) -> String {
    let part = chance_intact
        .map(|c| format!(" × {} part chance (Intact)", percent(c)))
        .unwrap_or_default();
    format!(
        "Per mission reward: {} chance of {}{part} = {}",
        percent(f.mission.relic_chance),
        f.relic,
        percent(f.part_chance)
    )
}
