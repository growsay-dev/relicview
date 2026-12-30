//! The live game state for the Game state page: resets, cycles, fissures, missions,
//! bounties, challenges, traders and events.
//!
//! Source: the warframestat.us world state (`/pc`), the parsed version of the state the
//! game itself downloads. Each part is read on its own (one module per Game state tab),
//! so one part the API changes or leaves out doesn't hide the rest.

mod bounties;
mod challenges;
mod cycles;
mod missions;
mod overview;
mod shared_lib;
mod traders;

use anyhow::{Context, Result};
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use bounties::{Bounty, BountyBoard, SyndicateNodes};
pub use challenges::{
    Archimedea, ArchimedeaMission, Calendar, CalendarDay, ChallengeKind, Circuit,
    ConclaveChallenge, Descendia, Modifier, Nightwave, NightwaveChallenge, WeeklyExtras,
};
pub use cycles::{Cycle, CycleKind, CycleNow};
pub use missions::{
    Alert, Fissure, FissureKind, FissureTier, Invasion, InvasionSide, SpecialMission, StageMission,
    StagedMissions,
};
pub use overview::{Acolyte, Booster, Construction, GameEvent, NewsItem};
pub use traders::{DailyDeal, SteelPathHonors, TraderItem, VoidTrader};

/// Everything the Game state page shows apart from Prime Resurgence (which RelicView
/// already keeps, see [`crate::Resurgence`]). Every part may be empty: the API leaves
/// things out, and copies cached by earlier versions lack newer parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldState {
    /// When this was downloaded.
    pub fetched: Timestamp,

    // Overview
    #[serde(default)]
    pub cycles: Vec<Cycle>,
    #[serde(default)]
    pub events: Vec<GameEvent>,
    #[serde(default)]
    pub boosters: Vec<Booster>,
    #[serde(default)]
    pub acolytes: Vec<Acolyte>,
    #[serde(default)]
    pub construction: Option<Construction>,
    #[serde(default)]
    pub news: Vec<NewsItem>,
    /// When Warframe's newest known major or minor patch (not a hotfix) came out.
    #[serde(default)]
    pub last_patch: Option<Timestamp>,

    // Fissures and missions
    #[serde(default)]
    pub fissures: Vec<Fissure>,
    #[serde(default)]
    pub sortie: Option<StagedMissions>,
    #[serde(default)]
    pub archon_hunt: Option<StagedMissions>,
    #[serde(default)]
    pub alerts: Vec<Alert>,
    #[serde(default)]
    pub invasions: Vec<Invasion>,
    #[serde(default)]
    pub kuva: Vec<SpecialMission>,
    #[serde(default)]
    pub arbitration: Option<SpecialMission>,

    // Bounties
    #[serde(default)]
    pub bounty_boards: Vec<BountyBoard>,
    #[serde(default)]
    pub syndicate_nodes: Vec<SyndicateNodes>,
    /// When each syndicate's board changes, by its world-state name (e.g. "The
    /// Holdfasts", "TauFornaxSyndicate").
    #[serde(default)]
    pub board_changes: std::collections::BTreeMap<String, Timestamp>,

    // Challenges
    #[serde(default)]
    pub nightwave: Option<Nightwave>,
    #[serde(default)]
    pub circuit: Option<Circuit>,
    #[serde(default)]
    pub archimedeas: Vec<Archimedea>,
    #[serde(default)]
    pub descendia: Option<Descendia>,
    #[serde(default)]
    pub calendar: Option<Calendar>,
    #[serde(default)]
    pub conclave: Vec<ConclaveChallenge>,
    #[serde(default)]
    pub extras: WeeklyExtras,

    // Traders
    #[serde(default)]
    pub void_traders: Vec<VoidTrader>,
    #[serde(default)]
    pub daily_deals: Vec<DailyDeal>,
    #[serde(default)]
    pub steel_path: Option<SteelPathHonors>,
}

/// One timer in the Resets list.
#[derive(Debug, Clone, PartialEq)]
pub struct Reset {
    /// e.g. "Archon Hunt".
    pub name: &'static str,
    /// e.g. "Archon Amar", or what resets.
    pub detail: String,
    pub at: Timestamp,
}

impl WorldState {
    /// Read the warframestat.us world state. Parts that are missing or malformed are
    /// left out.
    pub fn parse(json: &str, fetched: Timestamp) -> Result<WorldState> {
        let root: Value = serde_json::from_str(json).context("world state isn't JSON")?;
        Ok(WorldState {
            fetched,
            cycles: cycles::read_cycles(&root),
            events: overview::read_events(&root),
            boosters: overview::read_boosters(&root),
            acolytes: overview::read_acolytes(&root),
            construction: overview::read_construction(&root),
            news: overview::read_news(&root),
            last_patch: overview::read_last_patch(&root),
            fissures: missions::read_fissures(&root),
            sortie: missions::read_sortie(&root),
            archon_hunt: missions::read_archon_hunt(&root),
            alerts: missions::read_alerts(&root),
            invasions: missions::read_invasions(&root),
            kuva: missions::read_kuva(&root),
            arbitration: missions::read_arbitration(&root),
            bounty_boards: bounties::read_bounty_boards(&root),
            syndicate_nodes: bounties::read_syndicate_nodes(&root),
            board_changes: bounties::read_board_changes(&root),
            nightwave: challenges::read_nightwave(&root),
            circuit: challenges::read_circuit(&root),
            archimedeas: challenges::read_archimedeas(&root),
            descendia: challenges::read_descendia(&root),
            calendar: challenges::read_calendar(&root),
            conclave: challenges::read_conclave(&root),
            extras: challenges::read_extras(&root),
            void_traders: traders::read_void_traders(&root),
            daily_deals: traders::read_daily_deals(&root),
            steel_path: traders::read_steel_path(&root),
        })
    }

    /// Whether Warframe has had a major or minor patch since this version of RelicView was
    /// built, so what's built into it may be out of date.
    pub fn patched_since_build(&self) -> bool {
        let built: i64 = env!("RELICVIEW_BUILT_AT")
            .parse()
            .expect("the build script writes whole seconds");
        self.last_patch
            .is_some_and(|patch| patch.as_second() > built)
    }

    /// The resets to show, soonest first. Ones the data has fall back to the daily or
    /// weekly reset once the data is out of date, so they stay right offline.
    pub fn resets(&self, now: Timestamp) -> Vec<Reset> {
        let weekly = weekly_reset_after(now);
        let daily = daily_reset_after(now);

        let mut resets = vec![
            Reset {
                name: "Daily reset",
                detail: "Syndicate standing limit, daily tribute, Simaris and Sanctuary scans"
                    .to_owned(),
                at: daily,
            },
            Reset {
                name: "Weekly reset",
                detail: "Nightwave weekly challenges, the Circuit, Archimedea, Descendia, \
                         Kahl's Garrison"
                    .to_owned(),
                at: weekly,
            },
            Reset {
                name: "Maroo's Ayatan Treasure Hunt",
                detail: "Weekly mission from Maroo in Maroo's Bazaar (Mars)".to_owned(),
                at: weekly,
            },
        ];
        match &self.archon_hunt {
            // An out-of-date hunt's Archon is last week's, so it isn't named.
            Some(hunt) if hunt.expiry > now => resets.push(Reset {
                name: "Archon Hunt",
                detail: hunt.boss.clone(),
                at: hunt.expiry,
            }),
            _ => resets.push(Reset {
                name: "Archon Hunt",
                detail: "New Archon and missions".to_owned(),
                at: weekly,
            }),
        }
        if let Some(sortie) = &self.sortie {
            let fresh = sortie.expiry > now;
            resets.push(Reset {
                name: "Sortie",
                detail: if fresh && !sortie.boss.is_empty() {
                    sortie.boss.clone()
                } else {
                    "New missions".to_owned()
                },
                // Sorties last a day, so an old one's time is moved on by whole days.
                at: next_occurrence(sortie.expiry, SignedDuration::from_hours(24), now),
            });
        }
        if let Some(honors) = &self.steel_path {
            let fresh = honors.expiry > now;
            resets.push(Reset {
                name: "Steel Path Honors",
                detail: if fresh {
                    format!("Teshin's reward: {}", honors.reward)
                } else {
                    "Teshin's next reward".to_owned()
                },
                at: if fresh { honors.expiry } else { weekly },
            });
        }
        resets.sort_by_key(|r| r.at);
        resets
    }

    /// Events that haven't ended by `now`.
    pub fn active_events(&self, now: Timestamp) -> impl Iterator<Item = &GameEvent> {
        self.events
            .iter()
            .filter(move |e| e.expiry.is_none_or(|end| end > now))
    }

    /// Fissures still open at `now`.
    pub fn open_fissures(&self, now: Timestamp) -> impl Iterator<Item = &Fissure> {
        self.fissures.iter().filter(move |f| f.expiry > now)
    }

    /// The soonest time after `now` at which something from the data runs out. The page
    /// downloads a new state then. Fissures (which run out every few minutes) only count
    /// once a whole tier's would be gone.
    pub fn next_expiry(&self, now: Timestamp) -> Option<Timestamp> {
        let staged = [&self.archon_hunt, &self.sortie]
            .into_iter()
            .flatten()
            .map(|m| m.expiry);
        let latest_fissure_per_tier = FissureTier::ALL.into_iter().filter_map(|tier| {
            self.fissures
                .iter()
                .filter(|f| f.tier == tier)
                .map(|f| f.expiry)
                .max()
        });
        staged
            .chain(self.steel_path.as_ref().map(|s| s.expiry))
            .chain(self.events.iter().filter_map(|e| e.expiry))
            .chain(self.alerts.iter().map(|a| a.expiry))
            .chain(self.bounty_boards.iter().map(|b| b.expiry))
            .chain(self.daily_deals.iter().map(|d| d.expiry))
            .chain(self.void_traders.iter().flat_map(|t| [t.arrives, t.leaves]))
            .chain(latest_fissure_per_tier)
            .filter(|t| *t > now)
            .min()
    }
}

/// The weekly reset: Monday 00:00 UTC (Archon Hunt, Maroo's Ayatan hunt, Nightwave and
/// more).
pub fn weekly_reset_after(now: Timestamp) -> Timestamp {
    let today = now.to_zoned_datetime(TimeZone::UTC).date();
    let days_since_monday = i64::from(today.weekday().since(Weekday::Monday));
    let monday = today
        .checked_add((7 - days_since_monday).days())
        .expect("dates near today are in range");
    midnight_utc(monday)
}

/// The daily reset: 00:00 UTC.
pub fn daily_reset_after(now: Timestamp) -> Timestamp {
    let today = now.to_zoned_datetime(TimeZone::UTC).date();
    midnight_utc(today.tomorrow().expect("dates near today are in range"))
}

fn midnight_utc(date: jiff::civil::Date) -> Timestamp {
    date.to_zoned_datetime(TimeZone::UTC)
        .expect("midnight UTC always exists")
        .timestamp()
}

/// `at`, moved forward by whole `period`s until it's after `now`.
fn next_occurrence(at: Timestamp, period: SignedDuration, now: Timestamp) -> Timestamp {
    if at > now {
        return at;
    }
    let periods = now.duration_since(at).as_secs() / period.as_secs() + 1;
    at.checked_add(SignedDuration::from_secs(periods * period.as_secs()))
        .unwrap_or(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    /// Trimmed from a real `/pc` response (2026-12-24).
    const SAMPLE: &str = r#"{
      "archonHunt": {"expiry": "2026-12-28T00:00:00.000Z", "boss": "Archon Amar",
        "missions": [{"node": "Augustus (Mars)", "type": "Mobile Defense"}]},
      "sortie": {"expiry": "2026-12-24T17:00:00.000Z", "boss": "Lephantis", "variants": []},
      "steelPath": {"currentReward": {"name": "Rifle Riven Mod", "cost": 75},
                    "expiry": "2026-12-27T23:59:59.000Z"},
      "earthCycle": {"expiry": "2026-12-24T04:00:00.201Z", "state": "day"},
      "fissures": [{"node": "Ani (Void)", "missionType": "Survival", "tier": "Meso",
                    "expiry": "2026-12-24T03:20:00Z"}],
      "events": []
    }"#;

    #[test]
    fn only_a_patch_after_the_build_counts() {
        let mut ws = WorldState::parse("{}", Timestamp::UNIX_EPOCH).unwrap();
        assert!(!ws.patched_since_build(), "no known patch");
        ws.last_patch = Some(at("2026-12-09T15:55:00Z"));
        assert!(!ws.patched_since_build(), "older than the build");
        ws.last_patch = Some(at("2100-01-01T00:00:00Z"));
        assert!(ws.patched_since_build());
    }

    #[test]
    fn reads_every_part_and_old_caches_still_load() {
        let ws = WorldState::parse(SAMPLE, at("2026-12-24T03:15:00Z")).unwrap();
        assert_eq!(ws.archon_hunt.as_ref().unwrap().boss, "Archon Amar");
        assert_eq!(ws.cycles.len(), 1);
        assert_eq!(ws.fissures.len(), 1);
        // A copy cached before most parts existed.
        let old = r#"{"fetched": "2026-12-24T03:15:00Z", "cycles": []}"#;
        let cached: WorldState = serde_json::from_str(old).unwrap();
        assert!(cached.fissures.is_empty() && cached.nightwave.is_none());
        assert!(WorldState::parse("not json", Timestamp::UNIX_EPOCH).is_err());
    }

    #[test]
    fn next_download_waits_for_a_whole_fissure_tier() {
        let ws = WorldState::parse(SAMPLE, at("2026-12-24T03:15:00Z")).unwrap();
        let now = at("2026-12-24T03:15:00Z");
        assert_eq!(ws.next_expiry(now), Some(at("2026-12-24T03:20:00Z")));
        assert_eq!(
            ws.next_expiry(at("2026-12-24T03:21:00Z")),
            Some(at("2026-12-24T17:00:00Z"))
        );
        assert_eq!(ws.open_fissures(at("2026-12-24T03:21:00Z")).count(), 0);
    }

    #[test]
    fn weekly_and_daily_resets_are_midnight_utc() {
        // 2026-12-24 is a Thursday.
        assert_eq!(
            weekly_reset_after(at("2026-12-24T03:15:00Z")),
            at("2026-12-28T00:00:00Z")
        );
        // At exactly the reset, the next one is a week away.
        assert_eq!(
            weekly_reset_after(at("2026-12-28T00:00:00Z")),
            at("2027-01-04T00:00:00Z")
        );
        assert_eq!(
            daily_reset_after(at("2026-12-24T23:59:00Z")),
            at("2026-12-25T00:00:00Z")
        );
    }

    #[test]
    fn resets_stay_right_when_the_data_is_old() {
        let ws = WorldState::parse(SAMPLE, at("2026-12-24T03:15:00Z")).unwrap();
        // Two weeks later: the hunt and Honors have expired, the Sortie moved on by days.
        let now = at("2027-01-07T12:00:00Z");
        let resets = ws.resets(now);
        let find = |name: &str| resets.iter().find(|r| r.name == name).unwrap();
        assert_eq!(find("Archon Hunt").at, at("2027-01-11T00:00:00Z"));
        assert_eq!(find("Archon Hunt").detail, "New Archon and missions");
        assert_eq!(find("Sortie").at, at("2027-01-07T17:00:00Z"));
        assert_eq!(find("Steel Path Honors").at, at("2027-01-11T00:00:00Z"));
        assert_eq!(resets[0].name, "Sortie", "soonest first");
    }
}
