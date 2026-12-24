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
    /// Resources that enemies drop themselves, e.g. Neural Sensors from Raptors.
    pub enemy_resources: Vec<EnemyResourceDrop>,
    /// Bounty reward tables: the Ostrons', Solaris United's and the Entrati's, and those
    /// of the syndicates whose bounties the game picks itself (the Holdfasts, Cavia, the
    /// Hex; see [`crate::reward_boards`]).
    pub bounty_rewards: Vec<BountyReward>,
    /// Every other reward a non-Prime part can come from: enemies' blueprint drops, key
    /// missions, special missions and the Sortie.
    pub other_drops: Vec<OtherDrop>,
}

/// A reward that isn't a star chart mission's, a relic's or a bounty's, e.g. Hildryn's
/// Neuroptics Blueprint at 38.72% from the Exploiter Orb.
#[derive(Debug, Clone, PartialEq)]
pub struct OtherDrop {
    pub kind: OtherDropKind,
    /// The enemy, key or mission, e.g. "Exploiter Orb", "Recover The Orokin Archive" or
    /// "Arbitrations". "Sortie" for the Sortie.
    pub source: String,
    /// "A", "B" or "C" for rewards that rotate.
    pub rotation: Option<String>,
    pub item: String,
    pub rarity: String,
    /// Percent chance per reward, or per kill for an enemy.
    pub chance: f64,
}

/// Where an [`OtherDrop`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OtherDropKind {
    /// An enemy's blueprint drop (the drop tables' "blueprintLocations").
    Enemy,
    /// A mission started with a key, e.g. an Orokin Derelict assassination.
    Key,
    /// A mission outside the star chart's reward tables, e.g. Arbitrations or the Kuva
    /// Flood (the drop tables' "transientRewards").
    Special,
    /// The daily Sortie's reward.
    Sortie,
}

impl OtherDropKind {
    pub const ALL: [OtherDropKind; 4] = [
        OtherDropKind::Enemy,
        OtherDropKind::Key,
        OtherDropKind::Special,
        OtherDropKind::Sortie,
    ];

    /// How it's written in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            OtherDropKind::Enemy => "enemy",
            OtherDropKind::Key => "key",
            OtherDropKind::Special => "special",
            OtherDropKind::Sortie => "sortie",
        }
    }

    /// The kind written as [`Self::as_str`] writes it.
    pub fn from_database(text: &str) -> Option<OtherDropKind> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// One reward of a bounty level, e.g. "500 Endo" at 17.39% for the Zariman's level
/// 50-55 bounties.
#[derive(Debug, Clone, PartialEq)]
pub struct BountyReward {
    /// The drop tables' section, e.g. "zarimanRewards".
    pub table: String,
    /// As the drop tables write it, e.g. "Level  50 - 55 Zariman Bounty".
    pub level: String,
    /// "A", "B" or "C": which completion of the bounty it's for.
    pub rotation: Option<String>,
    /// e.g. "Final stage".
    pub stage: Option<String>,
    pub item: String,
    pub rarity: String,
    /// Percent chance that the reward is `item`.
    pub chance: f64,
}

/// An enemy's chance per kill of dropping a resource.
#[derive(Debug, Clone, PartialEq)]
pub struct EnemyResourceDrop {
    pub enemy: String,
    pub resource: String,
    /// Percent chance per kill.
    pub chance: f64,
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
    /// "Hide vaulted" checked on the Arsenal lists (Warframes, Primary, ...). Saved as
    /// `hide_vaulted_warframes` before weapons were added.
    #[serde(default, alias = "hide_vaulted_warframes")]
    pub hide_vaulted_primes: bool,
    /// "Hide vaulted" checked on the Relics page.
    #[serde(default)]
    pub hide_vaulted_relics: bool,
    /// Light background theme instead of dark.
    #[serde(default)]
    pub light_mode: bool,
    /// The user's own colors. Before 0.4.2 only the two highlights had one, saved as
    /// `resurgence_color` and `prime_legends_color` (see `preference_rows`).
    #[serde(default)]
    pub colors: ColorChoices,
    /// Expandable sections (e.g. a part's relic list) start opened rather than closed.
    #[serde(default = "yes")]
    pub sections_start_open: bool,
    /// Order of the Arsenal lists. Saved as `warframe_list_order` before weapons were
    /// added.
    #[serde(default, alias = "warframe_list_order")]
    pub prime_list_order: ListOrder,
    /// Order of the relic list.
    #[serde(default)]
    pub relic_list_order: ListOrder,
    /// Which warframes and weapons the Arsenal lists show (the "Show" dropdown).
    #[serde(default)]
    pub arsenal_list_shows: ArsenalShows,
    /// Squad size and refinement that relic drop chances are shown for.
    #[serde(default)]
    pub chances: ChanceSettings,
    /// How many places Back can return to (see `HISTORY_SIZES`).
    #[serde(default = "default_history_size")]
    pub history_size: usize,
    /// Check for a new RelicView release every time the app starts. Saved as
    /// `auto_update` in 0.3.
    #[serde(default = "yes", alias = "auto_update")]
    pub check_for_updates_at_startup: bool,
    /// When the startup check finds a new release, ask before installing it. Off
    /// installs it straight away and restarts.
    #[serde(default = "yes")]
    pub ask_before_updating: bool,
    /// The warframe or weapon last open on each Arsenal tab, which the tab opens on.
    #[serde(default)]
    pub last_opened: LastOpened,
}

/// The warframe or weapon last open on each Arsenal tab, e.g. "Kullervo Prime" on
/// Warframes. `None` for a tab nothing has been opened on yet: it opens on the first
/// item of its list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LastOpened {
    pub warframe: Option<String>,
    pub primary: Option<String>,
    pub secondary: Option<String>,
    pub melee: Option<String>,
}

impl LastOpened {
    /// The item last open on the `kind` tab.
    pub fn get(&self, kind: ArsenalKind) -> Option<&str> {
        let name = match kind {
            ArsenalKind::Warframe => &self.warframe,
            ArsenalKind::Primary => &self.primary,
            ArsenalKind::Secondary => &self.secondary,
            ArsenalKind::Melee => &self.melee,
        };
        name.as_deref()
    }

    /// Remember `name` as the item last open on the `kind` tab.
    pub fn set(&mut self, kind: ArsenalKind, name: &str) {
        let slot = match kind {
            ArsenalKind::Warframe => &mut self.warframe,
            ArsenalKind::Primary => &mut self.primary,
            ArsenalKind::Secondary => &mut self.secondary,
            ArsenalKind::Melee => &mut self.melee,
        };
        *slot = Some(name.to_owned());
    }
}

/// A custom color for each thing the app colors, as "#RRGGBB". `None` uses the built-in
/// color for the current theme (light or dark). What each one colors, and the built-in
/// colors, are in the app's theme module (`relicview-gui`'s `ui/shared_lib/theme.rs`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ColorChoices {
    // The interface.
    pub background: Option<String>,
    pub panel: Option<String>,
    pub card: Option<String>,
    pub card_border: Option<String>,
    pub field: Option<String>,
    pub accent: Option<String>,
    pub text: Option<String>,
    pub secondary_text: Option<String>,
    pub heading: Option<String>,
    pub link: Option<String>,
    // Emphasis.
    pub good: Option<String>,
    pub warning: Option<String>,
    pub bad: Option<String>,
    pub chance: Option<String>,
    pub credits: Option<String>,
    // Highlights.
    pub resurgence: Option<String>,
    pub prime_legends: Option<String>,
    // Relic reward rarities.
    pub common: Option<String>,
    pub uncommon: Option<String>,
    pub rare: Option<String>,
    // Relic tiers.
    pub lith: Option<String>,
    pub meso: Option<String>,
    pub neo: Option<String>,
    pub axi: Option<String>,
    pub requiem: Option<String>,
    pub omnia: Option<String>,
    // Factions.
    pub grineer: Option<String>,
    pub corpus: Option<String>,
    pub infested: Option<String>,
    pub orokin: Option<String>,
    pub murmur: Option<String>,
    pub narmer: Option<String>,
    pub scaldra: Option<String>,
    pub techrot: Option<String>,
    // Day and night cycles.
    pub warm_phase: Option<String>,
    pub cool_phase: Option<String>,
    // The sidebar's pages.
    pub page_arsenal: Option<String>,
    pub page_relics: Option<String>,
    pub page_game_state: Option<String>,
    pub page_search: Option<String>,
    pub page_wiki: Option<String>,
    pub page_settings: Option<String>,
}

/// The history sizes Settings offers, and the default.
pub const HISTORY_SIZES: std::ops::RangeInclusive<usize> = 1..=500;
pub const DEFAULT_HISTORY_SIZE: usize = 50;

fn default_history_size() -> usize {
    DEFAULT_HISTORY_SIZE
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

/// Which warframes and weapons an Arsenal list shows (the "Show" dropdown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
pub enum ArsenalShows {
    /// The Primes, then the non-Primes.
    #[default]
    All,
    Primes,
    NonPrimes,
}

impl ArsenalShows {
    pub const ALL: [ArsenalShows; 3] = [
        ArsenalShows::All,
        ArsenalShows::Primes,
        ArsenalShows::NonPrimes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ArsenalShows::All => "All",
            ArsenalShows::Primes => "Primes",
            ArsenalShows::NonPrimes => "Non-Primes",
        }
    }

    /// The list shows the Primes.
    pub fn primes(self) -> bool {
        self != ArsenalShows::NonPrimes
    }

    /// The list shows the non-Primes.
    pub fn non_primes(self) -> bool {
        self != ArsenalShows::Primes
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
            hide_vaulted_primes: false,
            hide_vaulted_relics: false,
            light_mode: false,
            colors: ColorChoices::default(),
            sections_start_open: true,
            history_size: DEFAULT_HISTORY_SIZE,
            prime_list_order: ListOrder::default(),
            relic_list_order: ListOrder::default(),
            chances: ChanceSettings::default(),
            check_for_updates_at_startup: true,
            ask_before_updating: true,
            last_opened: LastOpened::default(),
            arsenal_list_shows: ArsenalShows::All,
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
    /// How many of this part the Prime takes: 2 for Nami Skyla Prime's Blade, 1 for most.
    pub needed: u64,
    /// The relics that hold it. Empty for a non-Prime's part, which drops elsewhere.
    pub relics: Vec<RelicOption>,
    pub ideal: Option<FarmOption>,
    pub preferred: Option<FarmOption>,
    /// Where a non-Prime's part drops (mission rewards, bounties, enemies, ...), most
    /// likely first. Empty for a Prime's part, which comes from relics.
    pub drops: Vec<PartDrop>,
    /// The most likely of `drops`.
    pub best_drop: Option<PartDrop>,
    /// The most likely of `drops` among the preferred mission types.
    pub preferred_drop: Option<PartDrop>,
    /// What building the part costs. `None` if the recipes couldn't be downloaded.
    pub recipe: Option<PartRecipe>,
}

/// A place that gives a non-Prime's part, e.g. Ash's Systems Blueprint at 38.72% from
/// a Grineer Galleon assassination.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartDrop {
    pub source: DropSource,
    /// Percent chance per reward, or per kill for an enemy.
    pub chance: f64,
}

/// Where a [`PartDrop`] comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DropSource {
    /// A star chart mission's reward.
    Mission {
        planet: String,
        node: String,
        game_mode: String,
        rotation: Option<String>,
    },
    /// A bounty's reward, e.g. "Level 30 - 40 Orb Vallis Bounty", rotation A, Stage 3.
    Bounty {
        bounty: String,
        rotation: Option<String>,
        stage: Option<String>,
    },
    /// An enemy's drop.
    Enemy { enemy: String },
    /// A key mission's reward, e.g. "Recover The Orokin Archive".
    Key {
        key: String,
        rotation: Option<String>,
    },
    /// A special mission's reward, e.g. "Arbitrations".
    Special {
        mission: String,
        rotation: Option<String>,
    },
    /// The daily Sortie's reward.
    Sortie,
}

impl DropSource {
    /// The mission type, for a star chart mission (to match the preferred types).
    pub fn game_mode(&self) -> Option<&str> {
        match self {
            DropSource::Mission { game_mode, .. } => Some(game_mode),
            _ => None,
        }
    }

    /// "A", "B" or "C" for rewards that rotate.
    pub fn rotation(&self) -> Option<&str> {
        match self {
            DropSource::Mission { rotation, .. }
            | DropSource::Bounty { rotation, .. }
            | DropSource::Key { rotation, .. }
            | DropSource::Special { rotation, .. } => rotation.as_deref(),
            DropSource::Enemy { .. } | DropSource::Sortie => None,
        }
    }
}

/// What a blueprint takes to build, and where to farm each resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartRecipe {
    pub credits: u64,
    pub resources: Vec<ResourceNeed>,
    /// Other warframes or weapons it's built from, e.g. 2 Bronco Prime for Akbronco
    /// Prime. They're built from their own blueprints, so they aren't resources.
    pub other_items: Vec<ItemCount>,
}

/// A number of a warframe or weapon, e.g. 2 Bronco Prime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemCount {
    pub name: String,
    pub count: u64,
    /// It's a Prime built from relics, not from a blueprint of its own.
    pub from_relics: bool,
}

/// One resource a recipe needs, and where to farm it (see [`crate::resources`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceNeed {
    /// e.g. "Neurodes".
    pub name: String,
    pub count: u64,
    /// Planets where enemies and containers drop it.
    pub planets: Vec<String>,
    /// Where RelicView suggests farming it (see `resources::farm`).
    pub suggested: Option<ResourceSpot>,
    /// The same among the preferred mission types.
    pub preferred: Option<ResourceSpot>,
    /// The enemy most likely to drop it.
    pub enemy: Option<EnemyDrop>,
}

/// A mission reward that can be a resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceMission {
    pub planet: String,
    pub node: String,
    pub game_mode: String,
    pub rotation: Option<String>,
    /// Percent chance per reward that it's some amount of the resource.
    pub chance: f64,
}

/// A place to farm a resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResourceSpot {
    /// A Dark Sector mission on a planet whose enemies and containers drop the resource,
    /// with that Dark Sector's bonus to resource drops.
    DarkSector(DarkSectorMission),
    /// Another mission on such a planet.
    Planet(PlanetMission),
    /// A mission whose rewards can be the resource.
    Reward(ResourceMission),
}

/// A Dark Sector mission, e.g. Zabala on Eris Mortem.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DarkSectorMission {
    pub planet: String,
    pub node: String,
    /// e.g. "Survival".
    pub game_mode: String,
    /// Bonus to resource drop chance, in percent (30 = +30%).
    pub resource_bonus: u32,
    pub levels: Option<EnemyLevels>,
}

/// A star chart mission, e.g. Ani, a Survival on the Void.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanetMission {
    pub planet: String,
    pub node: String,
    pub game_mode: String,
    /// `None` if DE's export doesn't list the node.
    pub levels: Option<EnemyLevels>,
}

/// The enemy levels of a mission, e.g. 20 to 25.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EnemyLevels {
    pub min: u32,
    pub max: u32,
}

/// An enemy that drops a resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EnemyDrop {
    pub enemy: String,
    /// Percent chance per kill.
    pub chance: f64,
}

// ---- Resources (the Wiki's Resources tab) ----------------------------------------------

/// One entry of the resource list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceSummary {
    /// e.g. "Neurodes".
    pub name: String,
    /// How many Prime warframe parts need it.
    pub used_in: usize,
}

/// Everything known about one resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceDetail {
    pub name: String,
    /// The in-game description, from Digital Extremes' game data.
    pub description: Option<String>,
    /// "Common", "Uncommon" or "Rare" if it's a planet resource.
    pub planet_rarity: Option<String>,
    /// Planets where enemies and containers drop it.
    pub planets: Vec<String>,
    /// The Dark Sector missions on those planets, suggested one first.
    pub dark_sectors: Vec<DarkSectorMission>,
    /// Where RelicView suggests farming it, as on a warframe part (see `resources::farm`).
    pub suggested: Option<ResourceSpot>,
    /// The same among the preferred mission types.
    pub preferred: Option<ResourceSpot>,
    /// Every mission reward that can be it, highest chance first.
    pub missions: Vec<ResourceMissionDrop>,
    /// Every enemy that drops it, most likely first.
    pub enemies: Vec<EnemyDrop>,
    /// Prime warframe parts that need it.
    pub used_in: Vec<RecipeUse>,
    /// The user's preferred mission types, to mark those missions.
    pub preferred_types: Vec<String>,
}

/// A mission (and rotation) that can reward a resource, with how much it gives.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResourceMissionDrop {
    /// Where, and the chance per reward that it's some amount of the resource.
    pub mission: ResourceMission,
    /// Each stack size it can come in, smallest first, e.g. 1 at 15% and 2 at 10%.
    pub stacks: Vec<StackChance>,
    /// Average amount of the resource per reward, e.g. 0.35.
    pub expected_amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StackChance {
    pub amount: u64,
    /// Percent chance per reward.
    pub chance: f64,
}

/// A blueprint that needs a resource.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecipeUse {
    /// The Prime, e.g. "Volt Prime".
    pub prime: String,
    pub kind: ArsenalKind,
    /// e.g. "Neuroptics Blueprint".
    pub part: String,
    pub count: u64,
}

/// What a warframe or weapon is, which decides its Arsenal tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArsenalKind {
    Warframe,
    /// Rifles, shotguns, bows, ... (DE's "LongGuns").
    Primary,
    /// Pistols and other sidearms (DE's "Pistols").
    Secondary,
    Melee,
}

impl ArsenalKind {
    pub const ALL: [ArsenalKind; 4] = [
        ArsenalKind::Warframe,
        ArsenalKind::Primary,
        ArsenalKind::Secondary,
        ArsenalKind::Melee,
    ];

    /// "warframe", "primary weapon", ... for sentences.
    pub fn description(self) -> &'static str {
        match self {
            ArsenalKind::Warframe => "warframe",
            ArsenalKind::Primary => "primary weapon",
            ArsenalKind::Secondary => "secondary weapon",
            ArsenalKind::Melee => "melee weapon",
        }
    }
}

/// A warframe or weapon that relics don't hold parts of, in an Arsenal list: every
/// non-Prime, and the few Primes that never came from relics (Excalibur Prime).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NonPrimeSummary {
    /// e.g. "Ash".
    pub name: String,
    pub kind: ArsenalKind,
    /// At least one of its parts (or its blueprint) is in the drop tables. Otherwise
    /// it comes from somewhere they don't cover, such as the Market or a quest.
    pub has_drops: bool,
}

/// A Prime warframe or weapon in an Arsenal list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrimeSummary {
    /// e.g. "Volt Prime".
    pub name: String,
    pub kind: ArsenalKind,
    /// Parts with at least one relic that a current mission drops.
    pub farmable_parts: usize,
    pub total_parts: usize,
    /// Part of Prime Legends: permanently unvaulted, with every part farmable from
    /// relics that drop on Perita. See [`crate::plan::PRIME_LEGENDS_PLANET`].
    pub prime_legends: bool,
}

impl PrimeSummary {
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
/// A warframe or weapon's parts, where to get each one, and what building them takes.
pub struct ArsenalPlan {
    /// e.g. "Volt Prime" or "Ash".
    pub name: String,
    pub kind: ArsenalKind,
    /// A Prime whose parts come from relics. Otherwise its parts come from the drop
    /// tables' other rewards ([`PartPlan::drops`]), or from somewhere the drop tables
    /// don't cover (the Market, a quest, the Clan Dojo, ...).
    pub from_relics: bool,
    /// Its parts, the main blueprint first. Empty if DE's export has no recipe for it
    /// (Kuva Lich weapons, for one).
    pub parts: Vec<PartPlan>,
    /// What the whole item takes to build: every part's resources and credits added up.
    /// `None` until the recipes are downloaded.
    pub total_recipe: Option<PartRecipe>,
    pub preferred_types: Vec<String>,
    /// What the relic chances are for.
    pub chances: ChanceSettings,
    /// What it costs at the in-game Market, if it's sold there. Only looked up for
    /// non-Primes.
    pub market_price: Option<MarketPrice>,
}

/// What a warframe or weapon costs at the in-game Market. Either can be missing: some
/// are sold only built, some only as a blueprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketPrice {
    /// The built item, in platinum.
    pub platinum: Option<u32>,
    /// Its blueprint, in credits.
    pub blueprint_credits: Option<u32>,
}

impl MarketPrice {
    /// e.g. "75 platinum, or its blueprint for 35,000 credits".
    pub fn describe(&self) -> String {
        let thousands =
            |n: u32| crate::shared_lib::numbers::with_thousands_separators(u64::from(n));
        match (self.platinum, self.blueprint_credits) {
            (Some(platinum), Some(credits)) => format!(
                "{platinum} platinum, or its blueprint for {} credits",
                thousands(credits)
            ),
            (Some(platinum), None) => format!("{platinum} platinum"),
            (None, Some(credits)) => format!("its blueprint for {} credits", thousands(credits)),
            (None, None) => "no price listed".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn market_prices_are_described() {
        let both = MarketPrice {
            platinum: Some(75),
            blueprint_credits: Some(35000),
        };
        assert_eq!(
            both.describe(),
            "75 platinum, or its blueprint for 35,000 credits"
        );
        let blueprint_only = MarketPrice {
            platinum: None,
            ..both
        };
        assert_eq!(
            blueprint_only.describe(),
            "its blueprint for 35,000 credits"
        );
    }

    #[test]
    fn preferences_saved_before_weapons_keep_their_list_settings() {
        let json = r#"{"hide_vaulted_warframes":true,"warframe_list_order":"Source"}"#;
        let p: Preferences = serde_json::from_str(json).unwrap();
        assert!(p.hide_vaulted_primes);
        assert_eq!(p.prime_list_order, ListOrder::Source);
    }

    #[test]
    fn update_preferences_from_0_3_keep_their_choice_and_ask_first() {
        let p: Preferences = serde_json::from_str(r#"{"auto_update":false}"#).unwrap();
        assert!(!p.check_for_updates_at_startup);
        assert!(p.ask_before_updating, "asking is on unless turned off");
        let p: Preferences = serde_json::from_str("{}").unwrap();
        assert!(p.check_for_updates_at_startup && p.ask_before_updating);
    }

    #[test]
    fn preferences_saved_by_older_versions_still_load() {
        let p: Preferences = serde_json::from_str(r#"{"mission_types":["Survival"]}"#).unwrap();
        assert!(p.mission_types.contains("Survival"));
        assert!(!p.sidebar_collapsed && !p.hide_vaulted_primes && !p.hide_vaulted_relics);
        assert!(!p.light_mode && p.colors == ColorChoices::default());
        assert!(p.sections_start_open);
        assert_eq!(p.history_size, DEFAULT_HISTORY_SIZE);
        assert_eq!(p.prime_list_order, ListOrder::Name);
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
