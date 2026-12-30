//! What's going on right now: events, boosters, Acolytes, the Fomorian and Razorback
//! build-up, and the in-game news.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::shared_lib::json::{array, flag, number, reward_text, text, timestamp};

/// An active in-game event, e.g. a community operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameEvent {
    /// e.g. "Thermia Fractures".
    pub name: String,
    /// More about it, if the API has it.
    pub tooltip: Option<String>,
    /// Where it takes place, e.g. "Orb Vallis (Venus)".
    pub node: Option<String>,
    pub expiry: Option<Timestamp>,
    /// Progress in percent: the health left for "defend the target" events, otherwise
    /// the score reached out of the maximum.
    pub progress: Option<f64>,
    /// e.g. "Opticor Vandal + 50,000 credits".
    pub rewards: Vec<String>,
}

/// A game-wide booster, e.g. "2× Affinity".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Booster {
    pub description: String,
    pub expiry: Option<Timestamp>,
}

/// A roaming Acolyte (Stalker-style enemy).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Acolyte {
    /// e.g. "Angst".
    pub name: String,
    /// Health left, in percent.
    pub health: Option<f64>,
    /// Where it was last seen, if it's been found.
    pub last_seen: Option<String>,
    pub discovered: bool,
}

/// How far the Grineer Fomorian and the Corpus Razorback armada are towards attacking,
/// in percent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Construction {
    pub fomorian: Option<f64>,
    pub razorback: Option<f64>,
}

/// One item of the in-game news.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewsItem {
    pub message: String,
    pub link: Option<String>,
    pub date: Option<Timestamp>,
}

/// How many news items are kept (newest first).
const NEWS_KEPT: usize = 10;

pub(super) fn read_events(root: &Value) -> Vec<GameEvent> {
    array(root, "events")
        .iter()
        .filter_map(read_event)
        .collect()
}

fn read_event(event: &Value) -> Option<GameEvent> {
    let name = text(event, "description").or_else(|| text(event, "tag"))?;
    let progress = number(event, "health").or_else(|| {
        let (current, maximum) = (
            number(event, "currentScore")?,
            number(event, "maximumScore")?,
        );
        (maximum > 0.0).then(|| current / maximum * 100.0)
    });
    let rewards = array(event, "rewards")
        .iter()
        .filter_map(reward_text)
        .collect();
    Some(GameEvent {
        tooltip: text(event, "tooltip").filter(|t| *t != name),
        name,
        node: text(event, "node"),
        expiry: timestamp(event, "expiry"),
        progress: progress.map(|p| p.clamp(0.0, 100.0)),
        rewards,
    })
}

pub(super) fn read_boosters(root: &Value) -> Vec<Booster> {
    array(root, "globalUpgrades")
        .iter()
        .filter(|b| !flag(b, "expired"))
        .filter_map(|b| {
            let upgrade = text(b, "upgrade")?;
            let value = number(b, "upgradeOperationValue");
            let symbol = text(b, "operationSymbol").unwrap_or_default();
            let description = match value {
                // "x" means multiply: "2× Affinity".
                Some(v) if symbol == "x" => format!("{v}× {upgrade}"),
                Some(v) => format!("{symbol}{v} {upgrade}"),
                None => upgrade,
            };
            Some(Booster {
                description,
                expiry: timestamp(b, "expiry"),
            })
        })
        .collect()
}

pub(super) fn read_acolytes(root: &Value) -> Vec<Acolyte> {
    array(root, "persistentEnemies")
        .iter()
        .filter_map(|a| {
            // The API gives health as a fraction (0.83) in some versions, percent in others.
            let health = number(a, "healthPercent").map(|h| if h <= 1.0 { h * 100.0 } else { h });
            Some(Acolyte {
                name: text(a, "agentType")?,
                health,
                last_seen: text(a, "lastDiscoveredAt"),
                discovered: flag(a, "isDiscovered"),
            })
        })
        .collect()
}

pub(super) fn read_construction(root: &Value) -> Option<Construction> {
    let progress = root.get("constructionProgress")?;
    let construction = Construction {
        fomorian: number(progress, "fomorianProgress"),
        razorback: number(progress, "razorbackProgress"),
    };
    (construction.fomorian.is_some() || construction.razorback.is_some()).then_some(construction)
}

pub(super) fn read_news(root: &Value) -> Vec<NewsItem> {
    let mut news: Vec<NewsItem> = array(root, "news")
        .iter()
        .filter_map(|n| {
            let message = text(n, "message")?;
            Some(NewsItem {
                message,
                // Only web links; the app opens them in the browser.
                link: text(n, "link").filter(|l| l.starts_with("https://")),
                // Pinned items carry a 1970 placeholder date.
                date: timestamp(n, "date").filter(|d| d.as_second() > 0),
            })
        })
        .collect();
    news.sort_by_key(|n| std::cmp::Reverse(n.date));
    news.truncate(NEWS_KEPT);
    news
}

/// When Warframe's newest major or minor patch (45.0.0 or 45.1.0, not hotfix 45.0.5) in
/// the news came out.
pub(super) fn read_last_patch(root: &Value) -> Option<Timestamp> {
    array(root, "news")
        .iter()
        .filter(|n| text(n, "link").is_some_and(|link| is_major_or_minor_patch(&link)))
        .filter_map(|n| timestamp(n, "date"))
        .max()
}

/// Whether `link` is the patch notes of a version ending in 0, e.g.
/// "https://www.warframe.com/en/patch-notes/pc/45-1-0".
fn is_major_or_minor_patch(link: &str) -> bool {
    let Some((_, rest)) = link.split_once("/patch-notes/pc/") else {
        return false;
    };
    let version = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let numbers: Vec<&str> = version.split('-').collect();
    matches!(numbers.as_slice(), [_major, _minor, "0"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_events_boosters_and_acolytes() {
        let root = json!({
            "events": [
                {"description": "Thermia Fractures", "tooltip": "Close the fractures",
                 "node": "Orb Vallis (Venus)", "expiry": "2026-12-30T00:00:00.000Z",
                 "currentScore": 25, "maximumScore": 100,
                 "rewards": [{"asString": "Opticor Vandal"}, {"items": []}]},
                {"tooltip": "no name"}
            ],
            "globalUpgrades": [
                {"upgrade": "Affinity", "operationSymbol": "x", "upgradeOperationValue": 2,
                 "expiry": "2026-12-26T00:00:00.000Z"},
                {"upgrade": "Credits", "expired": true}
            ],
            "persistentEnemies": [
                {"agentType": "Angst", "healthPercent": 0.83, "isDiscovered": true,
                 "lastDiscoveredAt": "Tikal (Earth)"}
            ],
            "constructionProgress": {"fomorianProgress": "69.00", "razorbackProgress": "25.14"}
        });
        let events = read_events(&root);
        assert_eq!(events.len(), 1, "an event without a name is skipped");
        assert_eq!(events[0].progress, Some(25.0));
        assert_eq!(events[0].rewards, ["Opticor Vandal"]);
        let boosters = read_boosters(&root);
        assert_eq!(boosters.len(), 1);
        assert_eq!(boosters[0].description, "2× Affinity");
        let acolytes = read_acolytes(&root);
        assert_eq!(acolytes[0].health.map(f64::round), Some(83.0));
        assert_eq!(read_construction(&root).unwrap().fomorian, Some(69.0));
    }

    #[test]
    fn the_last_patch_is_major_or_minor_not_a_hotfix() {
        let notes = "https://www.warframe.com/en/patch-notes/pc";
        let root = json!({"news": [
            {"link": format!("{notes}/44-1-0"), "date": "2026-10-01T15:00:00.000Z"},
            {"link": format!("{notes}/45-0-0?utm_source=in-game"), "date": "2026-12-09T15:55:00.000Z"},
            {"link": format!("{notes}/45-0-5"), "date": "2026-12-17T16:31:00.000Z"},
            {"link": format!("{notes}/45-0-10"), "date": "2026-12-19T16:31:00.000Z"},
            {"link": "https://forums.warframe.com/topic/1-0-0", "date": "2026-12-20T00:00:00.000Z"}
        ]});
        let tau = "2026-12-09T15:55:00Z".parse().unwrap();
        assert_eq!(read_last_patch(&root), Some(tau));
        assert_eq!(read_last_patch(&json!({})), None);
    }

    #[test]
    fn news_is_newest_first_without_placeholder_dates() {
        let root = json!({"news": [
            {"message": "Pinned", "link": "https://discord.com/x", "date": "1970-01-01T00:00:00.000Z"},
            {"message": "Old", "date": "2026-11-01T00:00:00.000Z", "link": "javascript:alert(1)"},
            {"message": "New", "date": "2026-12-20T00:00:00.000Z"}
        ]});
        let news = read_news(&root);
        let messages: Vec<_> = news.iter().map(|n| n.message.as_str()).collect();
        assert_eq!(messages, ["New", "Old", "Pinned"]);
        assert_eq!(news[1].link, None, "only https links");
        assert_eq!(news[2].date, None);
    }
}
