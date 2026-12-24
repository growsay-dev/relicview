//! Rotating challenges: Nightwave, the Circuit, Deep and Temporal Archimedea, Descendia,
//! the 1999 Calendar, Conclave, the clan's weekly bonus planet and Simaris's target.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::shared_lib::json::{array, flag, number, text, texts, tidy_name, timestamp};

/// The current Nightwave season and its open challenges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Nightwave {
    /// e.g. "Season 18 (Intermission)".
    pub season: String,
    pub expiry: Option<Timestamp>,
    /// Daily first, then weekly, then elite weekly.
    pub challenges: Vec<NightwaveChallenge>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NightwaveChallenge {
    pub title: String,
    pub description: String,
    pub kind: ChallengeKind,
    pub standing: Option<u64>,
    pub expiry: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ChallengeKind {
    Daily,
    Weekly,
    EliteWeekly,
}

impl ChallengeKind {
    pub fn label(self) -> &'static str {
        match self {
            ChallengeKind::Daily => "Daily",
            ChallengeKind::Weekly => "Weekly",
            ChallengeKind::EliteWeekly => "Elite weekly",
        }
    }
}

/// This week's Circuit choices in Duviri.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Circuit {
    /// Warframes offered in the normal Circuit.
    pub warframes: Vec<String>,
    /// Incarnon weapons offered in the Steel Path Circuit.
    pub weapons: Vec<String>,
}

/// Deep Archimedea (Cavia) or Temporal Archimedea (the Hex) this week.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Archimedea {
    /// "Deep Archimedea" or "Temporal Archimedea".
    pub name: String,
    pub missions: Vec<ArchimedeaMission>,
    /// Conditions on the player for the whole run.
    pub personal_modifiers: Vec<Modifier>,
    pub expiry: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchimedeaMission {
    pub mission_type: String,
    pub faction: Option<String>,
    /// The mission's twist.
    pub deviation: Option<Modifier>,
    /// Optional extra difficulty; `hard` ones count for more.
    pub risks: Vec<Modifier>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Modifier {
    pub name: String,
    pub description: Option<String>,
    pub hard: bool,
}

/// This week's Descendia floors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Descendia {
    /// In floor order, e.g. "Interception · Sentients".
    pub floors: Vec<String>,
    pub expiry: Option<Timestamp>,
}

/// The 1999 Calendar for this week (Höllvania's season).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    /// e.g. "Spring".
    pub season: Option<String>,
    pub days: Vec<CalendarDay>,
    pub expiry: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalendarDay {
    /// The in-game 1999 date, e.g. "Apr 4".
    pub date: String,
    /// e.g. "To do: Make it personal — Kill 75 Scaldra Troops with Melee Weapons".
    pub entries: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConclaveChallenge {
    pub title: String,
    pub description: String,
    pub daily: bool,
    pub standing: Option<u64>,
    pub expiry: Option<Timestamp>,
}

/// Smaller weekly things.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WeeklyExtras {
    /// The clan's bonus planet for its weekly initiative, e.g. "Mercury".
    pub clan_bonus_planet: Option<String>,
    /// Cephalon Simaris's current Synthesis target, e.g. "Guardsman".
    pub simaris_target: Option<String>,
    /// The latest Kinepage message (1999).
    pub kinepage: Option<String>,
}

pub(super) fn read_nightwave(root: &Value) -> Option<Nightwave> {
    let nightwave = root.get("nightwave")?;
    let mut challenges: Vec<NightwaveChallenge> = array(nightwave, "activeChallenges")
        .iter()
        .filter_map(|c| {
            let kind = if flag(c, "isDaily") {
                ChallengeKind::Daily
            } else if flag(c, "isElite") {
                ChallengeKind::EliteWeekly
            } else {
                ChallengeKind::Weekly
            };
            Some(NightwaveChallenge {
                title: text(c, "title")?,
                // Unfinished ones carry a placeholder ("[PH] ... Desc").
                description: text(c, "desc")
                    .filter(|d| !d.starts_with("[PH]"))
                    .unwrap_or_default(),
                kind,
                standing: c.get("reputation").and_then(Value::as_u64),
                expiry: timestamp(c, "expiry"),
            })
        })
        .collect();
    challenges.sort_by_key(|c| c.kind);
    let number = nightwave.get("season").and_then(Value::as_u64);
    let intermission = text(nightwave, "tag").is_some_and(|t| t.contains("Intermission"));
    let season = match (number, intermission) {
        (Some(n), true) => format!("Season {n} (Intermission)"),
        (Some(n), false) => format!("Season {n}"),
        (None, true) => "Intermission".to_owned(),
        (None, false) => "Current season".to_owned(),
    };
    Some(Nightwave {
        season,
        expiry: timestamp(nightwave, "expiry"),
        challenges,
    })
}

pub(super) fn read_circuit(root: &Value) -> Option<Circuit> {
    let mut circuit = Circuit {
        warframes: Vec::new(),
        weapons: Vec::new(),
    };
    for group in array(root.get("duviriCycle")?, "choices") {
        match text(group, "category").as_deref() {
            Some("normal") => circuit.warframes = texts(group, "choices"),
            Some("hard") => circuit.weapons = texts(group, "choices"),
            _ => {}
        }
    }
    (!circuit.warframes.is_empty() || !circuit.weapons.is_empty()).then_some(circuit)
}

fn read_modifier(m: &Value) -> Option<Modifier> {
    Some(Modifier {
        name: text(m, "name")?,
        description: text(m, "description"),
        hard: flag(m, "isHard"),
    })
}

pub(super) fn read_archimedeas(root: &Value) -> Vec<Archimedea> {
    array(root, "archimedeas")
        .iter()
        .filter_map(|a| {
            let kind = tidy_name(&text(a, "typeKey").or_else(|| text(a, "type"))?, "CT_");
            let name = match kind.as_str() {
                "Lab" => "Deep Archimedea".to_owned(),
                "Hex" => "Temporal Archimedea".to_owned(),
                other => format!("{other} Archimedea"),
            };
            let missions = array(a, "missions")
                .iter()
                .filter_map(|m| {
                    Some(ArchimedeaMission {
                        mission_type: text(m, "missionType")?,
                        faction: text(m, "faction"),
                        deviation: m.get("deviation").and_then(read_modifier),
                        risks: array(m, "risks").iter().filter_map(read_modifier).collect(),
                    })
                })
                .collect();
            Some(Archimedea {
                name,
                missions,
                personal_modifiers: array(a, "personalModifiers")
                    .iter()
                    .filter_map(read_modifier)
                    .collect(),
                expiry: timestamp(a, "expiry"),
            })
        })
        .collect()
}

pub(super) fn read_descendia(root: &Value) -> Option<Descendia> {
    let descendia = root.get("descendia")?;
    let mut floors: Vec<(u64, String)> = array(descendia, "challenges")
        .iter()
        .filter_map(|c| {
            let index = c.get("index").and_then(Value::as_u64)?;
            let kind = tidy_name(&text(c, "typeKey").or_else(|| text(c, "type"))?, "DT_");
            let line = match text(c, "challenge") {
                Some(challenge) => format!("{kind} · {}", tidy_name(&challenge, "")),
                None => kind,
            };
            Some((index, line))
        })
        .collect();
    floors.sort_by_key(|(index, _)| *index);
    (!floors.is_empty()).then(|| Descendia {
        floors: floors.into_iter().map(|(_, line)| line).collect(),
        expiry: timestamp(descendia, "expiry"),
    })
}

pub(super) fn read_calendar(root: &Value) -> Option<Calendar> {
    let calendar = root.get("calendar")?;
    let days: Vec<CalendarDay> = array(calendar, "days")
        .iter()
        .filter_map(|day| {
            let date: Timestamp = timestamp(day, "date")?;
            let entries: Vec<String> = array(day, "events")
                .iter()
                .filter_map(calendar_entry)
                .collect();
            (!entries.is_empty()).then(|| CalendarDay {
                date: date
                    .to_zoned_datetime(jiff::tz::TimeZone::UTC)
                    .strftime("%b %-d")
                    .to_string(),
                entries,
            })
        })
        .collect();
    (!days.is_empty()).then(|| Calendar {
        season: text(calendar, "season"),
        days,
        expiry: timestamp(calendar, "expiry"),
    })
}

fn calendar_entry(event: &Value) -> Option<String> {
    let titled = |field: &str| -> Option<String> {
        let inner = event.get(field)?;
        let title = text(inner, "title")?;
        Some(match text(inner, "description") {
            Some(description) => format!("{title} — {description}"),
            None => title,
        })
    };
    match text(event, "type")?.as_str() {
        "To Do" => Some(format!("To do: {}", titled("challenge")?)),
        "Big Prize!" => Some(format!("Prize: {}", text(event, "reward")?)),
        "Override" => Some(format!("Upgrade: {}", titled("upgrade")?)),
        other => Some(format!(
            "{other}: {}",
            text(event, "reward").or_else(|| titled("challenge"))?
        )),
    }
}

pub(super) fn read_conclave(root: &Value) -> Vec<ConclaveChallenge> {
    array(root, "conclaveChallenges")
        .iter()
        .filter(|c| !flag(c, "rootChallenge"))
        .filter(|c| !text(c, "title").is_some_and(|t| is_internal_name(&t)))
        .filter_map(|c| {
            Some(ConclaveChallenge {
                title: text(c, "title")?,
                description: text(c, "description")?,
                daily: flag(c, "daily"),
                standing: number(c, "standing").map(|s| s as u64).filter(|s| *s > 0),
                expiry: timestamp(c, "expiry"),
            })
        })
        .collect()
}

/// Internal names come spelled out letter by letter, e.g. "P V P Timed Challenge
/// Speedball Goals M E D I U M".
fn is_internal_name(title: &str) -> bool {
    title.split(' ').filter(|word| word.len() == 1).count() >= 3
}

pub(super) fn read_extras(root: &Value) -> WeeklyExtras {
    WeeklyExtras {
        clan_bonus_planet: root
            .get("clanWeeklyInitiative")
            .and_then(|c| text(c, "bonusRegion")),
        simaris_target: root.get("simaris").and_then(|s| text(s, "target")),
        kinepage: root.get("kinepage").and_then(|k| text(k, "message")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_nightwave_and_circuit() {
        let root = json!({
            "nightwave": {"season": 18, "tag": "Radio Legion Intermission16 Syndicate",
                "expiry": "2027-03-08T00:00:00Z", "activeChallenges": [
                {"title": "Elite", "desc": "Hard", "isElite": true, "reputation": 7000},
                {"title": "Meltdown", "desc": "Kill 150", "isDaily": true, "reputation": 1000},
                {"title": "Weekly", "desc": "Do it", "reputation": 4500}]},
            "duviriCycle": {"choices": [
                {"category": "normal", "choices": ["Saryn", "Vauban", "Nova"]},
                {"category": "hard", "choices": ["Dera", "Cestra"]}]}
        });
        let nightwave = read_nightwave(&root).unwrap();
        assert_eq!(nightwave.season, "Season 18 (Intermission)");
        let order: Vec<_> = nightwave
            .challenges
            .iter()
            .map(|c| c.title.as_str())
            .collect();
        assert_eq!(order, ["Meltdown", "Weekly", "Elite"]);
        let circuit = read_circuit(&root).unwrap();
        assert_eq!(circuit.warframes, ["Saryn", "Vauban", "Nova"]);
        assert_eq!(circuit.weapons, ["Dera", "Cestra"]);
    }

    #[test]
    fn leaves_out_placeholders_and_internal_names() {
        let root = json!({
            "nightwave": {"activeChallenges": [
                {"title": "Bow Offense", "desc": "[PH] Season Weekly Bow Offense Desc"}]},
            "conclaveChallenges": [
                {"title": "P V P Timed Challenge Speedball Goals M E D I U M", "description": "x"},
                {"title": "Match Won", "description": "Win 6 matches"},
                {"title": "Root", "description": "y", "rootChallenge": true}]
        });
        assert_eq!(read_nightwave(&root).unwrap().challenges[0].description, "");
        let conclave = read_conclave(&root);
        assert_eq!(conclave.len(), 1);
        assert_eq!(conclave[0].title, "Match Won");
    }

    #[test]
    fn reads_archimedea_descendia_and_calendar() {
        let root = json!({
            "archimedeas": [{"type": "C T_ L A B", "typeKey": "C T_ L A B",
                "expiry": "2026-12-28T00:00:00Z",
                "missions": [{"faction": "Man in the Wall", "missionType": "Disruption",
                    "deviation": {"name": "Engorged Gruzzlings", "description": "All Eximus."},
                    "risks": [{"name": "Myopic Munitions", "isHard": true}]}],
                "personalModifiers": [{"name": "Dull Blades", "description": "-50% combo"}]}],
            "descendia": {"expiry": "2026-12-28T00:00:00Z", "challenges": [
                {"index": 2, "typeKey": "DT_UNIQUE", "challenge": "Horse Combat Only"},
                {"index": 1, "typeKey": "DT_INTERCEPTION", "challenge": "Sentients"}]},
            "calendar": {"season": "Spring", "days": [
                {"date": "1999-04-04T00:00:00.000Z", "events": [{"type": "To Do",
                    "challenge": {"title": "Make it personal", "description": "Kill 75"}}]},
                {"date": "1999-04-07T00:00:00.000Z", "events": [
                    {"type": "Big Prize!", "reward": "Arcane Pack"}]}]}
        });
        let archimedea = &read_archimedeas(&root)[0];
        assert_eq!(archimedea.name, "Deep Archimedea");
        assert!(archimedea.missions[0].risks[0].hard);
        let descendia = read_descendia(&root).unwrap();
        assert_eq!(
            descendia.floors,
            ["Interception · Sentients", "Unique · Horse Combat Only"]
        );
        let calendar = read_calendar(&root).unwrap();
        assert_eq!(calendar.days[0].date, "Apr 4");
        assert_eq!(
            calendar.days[0].entries,
            ["To do: Make it personal — Kill 75"]
        );
        assert_eq!(calendar.days[1].entries, ["Prize: Arcane Pack"]);
    }
}
