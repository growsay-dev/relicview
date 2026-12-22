//! Plain data types shared by the API, database, service and UI layers.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// One row of a drop table: `item` drops from `place` with `chance` percent.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, sqlx::FromRow)]
pub struct DropEntry {
    pub place: String,
    pub item: String,
    pub rarity: Option<String>,
    pub chance: f64,
}

// ---- Full drop-table dump, normalized ------------------------------------------------

/// Version of the downloaded drop data (from `info.json`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct DataInfo {
    pub hash: String,
    /// When Digital Extremes last changed the drop tables, in Unix milliseconds.
    pub modified: i64,
}

impl DataInfo {
    /// `modified` as a UTC calendar date, e.g. "2026-12-17".
    pub fn modified_date(&self) -> String {
        let (y, m, d) = civil_from_days(self.modified.div_euclid(86_400_000));
        format!("{y:04}-{m:02}-{d:02}")
    }
}

/// Days since 1970-01-01 to (year, month, day). Howard Hinnant's algorithm; avoids
/// pulling in a date library for one label.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// A star-chart node and what it rewards.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionNode {
    pub planet: String,
    pub node: String,
    /// "Survival", "Capture", ... as the drop tables name it.
    pub game_mode: String,
    pub is_event: bool,
    pub rewards: Vec<MissionReward>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MissionReward {
    /// "A", "B", "C" for rotation-based (endless) missions, `None` for a single
    /// end-of-mission reward.
    pub rotation: Option<String>,
    pub item: String,
    pub rarity: String,
    /// Percent chance that one reward from this table is `item`.
    pub chance: f64,
}

/// A relic's reward table at one refinement level.
#[derive(Debug, Clone, PartialEq)]
pub struct RelicTable {
    pub tier: String,
    pub name: String,
    /// "Intact", "Exceptional", "Flawless" or "Radiant".
    pub refinement: String,
    pub rewards: Vec<RelicReward>,
}

impl RelicTable {
    /// The name missions use for this relic, e.g. "Axi A6 Relic".
    pub fn full_name(&self) -> String {
        relic_full_name(&self.tier, &self.name)
    }
}

pub fn relic_full_name(tier: &str, name: &str) -> String {
    format!("{tier} {name} Relic")
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelicReward {
    pub item: String,
    pub rarity: String,
    pub chance: f64,
}

#[derive(Debug, Clone, Default)]
pub struct DropData {
    pub info: Option<DataInfo>,
    pub missions: Vec<MissionNode>,
    pub relics: Vec<RelicTable>,
}

// ---- User preferences ------------------------------------------------------------------

/// Settings the user changes in the app (stored in the database, not the config file).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Preferences {
    /// Mission types (game modes) the player likes to run, e.g. "Capture", "Survival".
    #[serde(default)]
    pub mission_types: BTreeSet<String>,
    /// Show only icons in the app's navigation sidebar.
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// "Hide vaulted" checked on the Warframes page.
    #[serde(default)]
    pub hide_vaulted_warframes: bool,
    /// "Hide vaulted" checked on the Relics page.
    #[serde(default)]
    pub hide_vaulted_relics: bool,
    /// Light background theme instead of dark.
    #[serde(default)]
    pub light_mode: bool,
    /// Pick the Prime Resurgence highlight color automatically (a gold suited to the theme).
    #[serde(default = "yes")]
    pub resurgence_color_auto: bool,
    /// Custom Prime Resurgence highlight color, "#RRGGBB", used when
    /// `resurgence_color_auto` is off.
    #[serde(default)]
    pub resurgence_color: Option<String>,
    /// Pick the Prime Legends highlight color automatically (a cyan suited to the
    /// theme).
    #[serde(default = "yes")]
    pub prime_legends_color_auto: bool,
    /// Custom Prime Legends highlight color, "#RRGGBB", used when
    /// `prime_legends_color_auto` is off.
    #[serde(default)]
    pub prime_legends_color: Option<String>,
    /// Order of the warframe list.
    #[serde(default)]
    pub warframe_list_order: ListOrder,
    /// Order of the relic list.
    #[serde(default)]
    pub relic_list_order: ListOrder,
    /// Squad size and refinement that relic drop chances are shown for.
    #[serde(default)]
    pub chances: ChanceSettings,
}

fn yes() -> bool {
    true
}

/// What relic drop chances are calculated for: how many players open the same relic,
/// and at which refinement. Chosen with the dropdowns on the pages that show chances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ChanceSettings {
    /// Players in the fissure squad, all opening the same relic (1-4); see
    /// [`crate::squad`].
    pub squad_size: u8,
    /// The refinement everyone opens their relic at.
    pub refinement: Refinement,
}

impl Default for ChanceSettings {
    fn default() -> Self {
        Self {
            squad_size: crate::squad::DEFAULT_PLAYERS,
            refinement: Refinement::Intact,
        }
    }
}

impl ChanceSettings {
    /// The squad size, kept within 1-4 even if the saved value isn't.
    pub fn players(&self) -> u8 {
        self.squad_size
            .clamp(crate::squad::MIN_PLAYERS, crate::squad::MAX_PLAYERS)
    }
}

/// How a list of warframes or relics is sorted (the "Sort" dropdown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
pub enum ListOrder {
    /// Alphabetical, with numbers in number order ("Lith A2" before "Lith A10").
    #[default]
    Name,
    /// Grouped by where it comes from: standard, then Prime Legends, then Prime
    /// Resurgence; alphabetical within each group.
    Source,
}

impl ListOrder {
    pub const ALL: [ListOrder; 2] = [ListOrder::Name, ListOrder::Source];

    pub fn label(self) -> &'static str {
        match self {
            ListOrder::Name => "Name",
            ListOrder::Source => "Source",
        }
    }
}

/// How far a relic has been refined with Void Traces. Higher refinements make the
/// Uncommon and Rare items more likely.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Deserialize, Serialize)]
pub enum Refinement {
    #[default]
    Intact,
    Exceptional,
    Flawless,
    Radiant,
}

impl Refinement {
    /// Least refined first.
    pub const ALL: [Refinement; 4] = [
        Refinement::Intact,
        Refinement::Exceptional,
        Refinement::Flawless,
        Refinement::Radiant,
    ];

    /// The name the drop data and the game use, e.g. "Radiant".
    pub fn name(self) -> &'static str {
        match self {
            Refinement::Intact => "Intact",
            Refinement::Exceptional => "Exceptional",
            Refinement::Flawless => "Flawless",
            Refinement::Radiant => "Radiant",
        }
    }

    /// Position in [`Refinement::ALL`], e.g. for indexing [`RelicItem::chances`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The refinement with this name, ignoring case ("radiant" works too).
    pub fn from_name(name: &str) -> Option<Refinement> {
        Refinement::ALL
            .into_iter()
            .find(|r| r.name().eq_ignore_ascii_case(name))
    }
}

impl std::fmt::Display for Refinement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// Lets the CLI parse `--refinement radiant`.
impl std::str::FromStr for Refinement {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Refinement::from_name(name)
            .ok_or_else(|| "expected intact, exceptional, flawless or radiant".to_owned())
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            mission_types: BTreeSet::new(),
            sidebar_collapsed: false,
            hide_vaulted_warframes: false,
            hide_vaulted_relics: false,
            light_mode: false,
            resurgence_color_auto: true,
            resurgence_color: None,
            prime_legends_color_auto: true,
            prime_legends_color: None,
            warframe_list_order: ListOrder::default(),
            relic_list_order: ListOrder::default(),
            chances: ChanceSettings::default(),
        }
    }
}

// ---- Warframe farming plan -------------------------------------------------------------

/// Where to farm one relic.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MissionOption {
    pub planet: String,
    pub node: String,
    pub game_mode: String,
    pub rotation: Option<String>,
    /// Percent chance per reward that the reward is this relic.
    pub relic_chance: f64,
}

/// One relic that contains a wanted part.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelicOption {
    pub relic: String,
    /// Rarity of the part inside the relic.
    pub rarity: String,
    /// Percent chance the squad gets the part when everyone opens this relic at the
    /// plan's refinement (see [`crate::squad`]; for a squad of 1 it's the relic's own
    /// chance).
    pub chance: f64,
    /// No current mission drops this relic.
    pub vaulted: bool,
    /// Best mission for this relic overall.
    pub ideal: Option<MissionOption>,
    /// Best mission for this relic among the preferred mission types.
    pub preferred: Option<MissionOption>,
}

/// The best way to get a part: a relic plus where to farm it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FarmOption {
    pub relic: String,
    pub mission: MissionOption,
    /// Percent chance per mission reward of getting a relic *and* the part from it
    /// (opened by the whole squad at the plan's refinement): relic chance × squad part
    /// chance.
    pub part_chance: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartPlan {
    /// Full item name, e.g. "Volt Prime Neuroptics Blueprint".
    pub item: String,
    /// Short label, e.g. "Neuroptics Blueprint".
    pub part: String,
    pub relics: Vec<RelicOption>,
    pub ideal: Option<FarmOption>,
    pub preferred: Option<FarmOption>,
}

/// A Prime warframe in the warframe list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WarframeSummary {
    /// e.g. "Volt Prime".
    pub name: String,
    /// Parts with at least one relic that a current mission drops.
    pub farmable_parts: usize,
    pub total_parts: usize,
    /// Part of Prime Legends: permanently unvaulted, with every part farmable from
    /// relics that drop on Perita. See [`crate::plan::PRIME_LEGENDS_PLANET`].
    pub prime_legends: bool,
}

impl WarframeSummary {
    /// Vaulted: at least one part can't currently be farmed, so the set can't be completed
    /// without trading.
    pub fn vaulted(&self) -> bool {
        self.farmable_parts < self.total_parts
    }
}

// ---- Relics ------------------------------------------------------------------------

/// A relic in the relic list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RelicSummary {
    /// e.g. "Axi A6 Relic".
    pub name: String,
    pub tier: String,
    pub vaulted: bool,
    /// A Prime Legends relic: it drops on Perita. See
    /// [`crate::plan::PRIME_LEGENDS_PLANET`].
    pub prime_legends: bool,
}

/// One item inside a relic, with its chance at each refinement.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelicItem {
    pub item: String,
    /// Rarity at Intact (Common / Uncommon / Rare).
    pub rarity: String,
    /// Percent chance the squad gets it at each refinement, in [`Refinement::ALL`] order
    /// (see [`crate::squad`]).
    pub chances: [Option<f64>; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelicDetail {
    pub relic: String,
    pub tier: String,
    pub vaulted: bool,
    /// Most common first.
    pub items: Vec<RelicItem>,
    pub ideal: Option<MissionOption>,
    pub preferred: Option<MissionOption>,
    /// Every non-event mission that drops it, best first.
    pub sources: Vec<MissionOption>,
    pub preferred_types: Vec<String>,
    /// What the chances in `items` are for; `refinement` is the one the user chose.
    pub chances: ChanceSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WarframePlan {
    /// e.g. "Volt Prime".
    pub warframe: String,
    pub parts: Vec<PartPlan>,
    pub preferred_types: Vec<String>,
    /// What the relic chances are for.
    pub chances: ChanceSettings,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_saved_by_older_versions_still_load() {
        let p: Preferences = serde_json::from_str(r#"{"mission_types":["Survival"]}"#).unwrap();
        assert!(p.mission_types.contains("Survival"));
        assert!(!p.sidebar_collapsed && !p.hide_vaulted_warframes && !p.hide_vaulted_relics);
        assert!(!p.light_mode && p.resurgence_color_auto && p.resurgence_color.is_none());
        assert!(p.prime_legends_color_auto && p.prime_legends_color.is_none());
        assert_eq!(p.warframe_list_order, ListOrder::Name);
        assert_eq!(p.relic_list_order, ListOrder::Name);
        assert_eq!(p.chances, ChanceSettings::default());
        assert_eq!(p.chances.squad_size, 4);
        assert_eq!(p.chances.refinement, Refinement::Intact);
        assert_eq!(
            p,
            Preferences {
                mission_types: p.mission_types.clone(),
                ..Default::default()
            }
        );
    }

    #[test]
    fn dates() {
        let info = |ms| DataInfo {
            hash: String::new(),
            modified: ms,
        };
        assert_eq!(info(0).modified_date(), "1970-01-01");
        assert_eq!(info(951_782_400_000).modified_date(), "2000-02-29");
        assert_eq!(info(1_797_517_349_000).modified_date(), "2026-12-17");
    }
}
