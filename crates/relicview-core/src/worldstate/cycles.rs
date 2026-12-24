//! Open-world and other repeating cycles: Earth's day and night, the Plains of Eidolon,
//! Orb Vallis, the Cambion Drift, the Zariman and Duviri's moods.
//!
//! Each cycle goes through a fixed list of states of fixed length, so [`Cycle::at`] can
//! work out the state at any time from the last one the data reported. That keeps the
//! page right between downloads, and offline.

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::shared_lib::json::{text, timestamp};

/// One cycle as the data last reported it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cycle {
    pub kind: CycleKind,
    /// The state the data reported, e.g. "day".
    pub state: String,
    /// When that state ends.
    pub ends: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CycleKind {
    /// Earth's own missions: 4 hours of day, 4 of night.
    Earth,
    /// The Plains of Eidolon (Cetus): 100 minutes of day, 50 of night.
    Cetus,
    /// Orb Vallis (Venus): 6 min 40 s warm, 20 min cold.
    Vallis,
    /// The Cambion Drift (Deimos): 100 minutes of Fass, 50 of Vome.
    Cambion,
    /// Which faction holds the Zariman: 150 minutes each.
    Zariman,
    /// Duviri's mood (the Spiral): five moods of 2 hours each.
    Duviri,
}

impl CycleKind {
    pub const ALL: [CycleKind; 6] = [
        CycleKind::Earth,
        CycleKind::Cetus,
        CycleKind::Vallis,
        CycleKind::Cambion,
        CycleKind::Zariman,
        CycleKind::Duviri,
    ];

    /// Where the cycle is, e.g. "Plains of Eidolon".
    pub fn place(self) -> &'static str {
        match self {
            CycleKind::Earth => "Earth",
            CycleKind::Cetus => "Plains of Eidolon",
            CycleKind::Vallis => "Orb Vallis",
            CycleKind::Cambion => "Cambion Drift",
            CycleKind::Zariman => "Zariman Ten Zero",
            CycleKind::Duviri => "Duviri",
        }
    }

    /// What the cycle decides, under the place, e.g. "Venus" or "Mood".
    pub fn subtitle(self) -> &'static str {
        match self {
            CycleKind::Earth => "Day and night",
            CycleKind::Cetus => "Earth",
            CycleKind::Vallis => "Venus",
            CycleKind::Cambion => "Deimos",
            CycleKind::Zariman => "Faction in control",
            CycleKind::Duviri => "The Spiral's mood",
        }
    }

    /// Its states in order, with how long each lasts. The cycle starts over after the
    /// last one.
    fn phases(self) -> &'static [(&'static str, SignedDuration)] {
        match self {
            CycleKind::Earth => EARTH,
            CycleKind::Cetus => CETUS,
            CycleKind::Vallis => VALLIS,
            CycleKind::Cambion => CAMBION,
            CycleKind::Zariman => ZARIMAN,
            CycleKind::Duviri => DUVIRI,
        }
    }

    /// The world-state field it's read from.
    fn field(self) -> &'static str {
        match self {
            CycleKind::Earth => "earthCycle",
            CycleKind::Cetus => "cetusCycle",
            CycleKind::Vallis => "vallisCycle",
            CycleKind::Cambion => "cambionCycle",
            CycleKind::Zariman => "zarimanCycle",
            CycleKind::Duviri => "duviriCycle",
        }
    }
}

const fn minutes(m: i64) -> SignedDuration {
    SignedDuration::from_secs(m * 60)
}

// Each cycle's states in order, with how long each lasts.
const EARTH: &[(&str, SignedDuration)] = &[("Day", minutes(240)), ("Night", minutes(240))];
const CETUS: &[(&str, SignedDuration)] = &[("Day", minutes(100)), ("Night", minutes(50))];
const VALLIS: &[(&str, SignedDuration)] = &[
    ("Warm", SignedDuration::from_secs(400)),
    ("Cold", minutes(20)),
];
const CAMBION: &[(&str, SignedDuration)] = &[("Fass", minutes(100)), ("Vome", minutes(50))];
const ZARIMAN: &[(&str, SignedDuration)] = &[("Corpus", minutes(150)), ("Grineer", minutes(150))];
const DUVIRI: &[(&str, SignedDuration)] = &[
    ("Sorrow", minutes(120)),
    ("Fear", minutes(120)),
    ("Joy", minutes(120)),
    ("Anger", minutes(120)),
    ("Envy", minutes(120)),
];

/// A cycle's state at some moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleNow {
    pub state: &'static str,
    pub ends: Timestamp,
    /// The state that comes next.
    pub next: &'static str,
}

impl Cycle {
    /// The state at `now`, carried forward from the last known one.
    pub fn at(&self, now: Timestamp) -> Option<CycleNow> {
        let phases = self.kind.phases();
        let mut index = phases
            .iter()
            .position(|(name, _)| name.eq_ignore_ascii_case(&self.state))?;
        let mut ends = self.ends;
        if ends <= now {
            // Skip whole cycles at once (the data may be days old), then step through
            // what's left.
            let period_secs: i64 = phases.iter().map(|(_, d)| d.as_secs()).sum();
            let whole_cycles = now.duration_since(ends).as_secs() / period_secs;
            ends = ends
                .checked_add(SignedDuration::from_secs(whole_cycles * period_secs))
                .ok()?;
            while ends <= now {
                index = (index + 1) % phases.len();
                ends = ends.checked_add(phases[index].1).ok()?;
            }
        }
        Some(CycleNow {
            state: phases[index].0,
            ends,
            next: phases[(index + 1) % phases.len()].0,
        })
    }
}

/// Every cycle the data has, in [`CycleKind::ALL`] order.
pub(super) fn read_cycles(root: &Value) -> Vec<Cycle> {
    CycleKind::ALL
        .into_iter()
        .filter_map(|kind| read_cycle(root, kind))
        .collect()
}

fn read_cycle(root: &Value, kind: CycleKind) -> Option<Cycle> {
    let cycle = root.get(kind.field())?;
    let state = text(cycle, "state")?;
    // Only states this cycle has, so `Cycle::at` can always continue it.
    let known = kind
        .phases()
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(&state));
    if !known {
        return None;
    }
    Some(Cycle {
        kind,
        state,
        ends: timestamp(cycle, "expiry")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn two_state_cycles_carry_on_after_the_data() {
        let vallis = Cycle {
            kind: CycleKind::Vallis,
            state: "cold".to_owned(),
            ends: at("2026-12-24T03:20:00Z"),
        };
        let before = vallis.at(at("2026-12-24T03:10:00Z")).unwrap();
        assert_eq!((before.state, before.next), ("Cold", "Warm"));
        assert_eq!(before.ends, at("2026-12-24T03:20:00Z"));
        // Cold ends at 03:20, then 6 min 40 s of warm.
        let warm = vallis.at(at("2026-12-24T03:21:00Z")).unwrap();
        assert_eq!(
            (warm.state, warm.ends),
            ("Warm", at("2026-12-24T03:26:40Z"))
        );
        // Ten whole cycles (266 min 40 s) later, it's at the same point again.
        let later = vallis.at(at("2026-12-24T07:47:40Z")).unwrap();
        assert_eq!(
            (later.state, later.ends),
            ("Warm", at("2026-12-24T07:53:20Z"))
        );
    }

    #[test]
    fn duviri_goes_through_five_moods() {
        let duviri = Cycle {
            kind: CycleKind::Duviri,
            state: "anger".to_owned(),
            ends: at("2026-12-24T04:00:00Z"),
        };
        let now = duviri.at(at("2026-12-24T03:00:00Z")).unwrap();
        assert_eq!((now.state, now.next), ("Anger", "Envy"));
        // Envy until 06:00, then back to Sorrow.
        let later = duviri.at(at("2026-12-24T06:30:00Z")).unwrap();
        assert_eq!((later.state, later.next), ("Sorrow", "Fear"));
        assert_eq!(later.ends, at("2026-12-24T08:00:00Z"));
    }

    #[test]
    fn unknown_states_are_skipped() {
        let root = serde_json::json!({
            "earthCycle": {"state": "dusk", "expiry": "2026-12-24T04:00:00Z"},
            "zarimanCycle": {"state": "corpus", "expiry": "2026-12-24T04:01:00Z"}
        });
        let kinds: Vec<_> = read_cycles(&root).iter().map(|c| c.kind).collect();
        assert_eq!(kinds, [CycleKind::Zariman]);
    }
}
