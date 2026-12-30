//! The app's look: every color it uses, the built-in colors for dark and light mode, the
//! user's own colors from Settings, and the egui style built from them.
//!
//! Each color has a [`ColorRole`]: what it's for (e.g. "Cards", "Grineer"). Drawing code
//! asks for a role with [`color`], or one of the helpers below it, and never names a color
//! itself, so every color can be changed in Settings.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Id, Margin, RichText, Shadow, Stroke, TextStyle, Theme,
};
use jiff::Timestamp;
use relicview_core::{ColorChoices, Preferences};

/// Something the app colors.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ColorRole {
    // The interface.
    Background,
    Panel,
    Card,
    CardBorder,
    Field,
    Accent,
    Text,
    SecondaryText,
    Heading,
    Link,
    // Emphasis.
    Good,
    Warning,
    Bad,
    Chance,
    Credits,
    // Highlights.
    Resurgence,
    PrimeLegends,
    // Relic reward rarities.
    Common,
    Uncommon,
    Rare,
    // Relic tiers.
    Lith,
    Meso,
    Neo,
    Axi,
    Requiem,
    Omnia,
    // Factions.
    Grineer,
    Corpus,
    Infested,
    Orokin,
    Murmur,
    Narmer,
    Scaldra,
    Techrot,
    // Day and night cycles.
    WarmPhase,
    CoolPhase,
    // The sidebar's pages.
    PageArsenal,
    PageRelics,
    PageGameState,
    PageSearch,
    PageWiki,
    PageSettings,
}

/// The groups Settings shows the colors in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorGroup {
    Interface,
    Emphasis,
    Highlights,
    Rarities,
    RelicTiers,
    Factions,
    Cycles,
    Pages,
}

impl ColorGroup {
    pub const ALL: [ColorGroup; 8] = [
        ColorGroup::Interface,
        ColorGroup::Emphasis,
        ColorGroup::Highlights,
        ColorGroup::Rarities,
        ColorGroup::RelicTiers,
        ColorGroup::Factions,
        ColorGroup::Cycles,
        ColorGroup::Pages,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ColorGroup::Interface => "Interface",
            ColorGroup::Emphasis => "Emphasis",
            ColorGroup::Highlights => "Highlights",
            ColorGroup::Rarities => "Relic reward rarities",
            ColorGroup::RelicTiers => "Relic tiers",
            ColorGroup::Factions => "Factions",
            ColorGroup::Cycles => "Day and night cycles",
            ColorGroup::Pages => "Sidebar pages",
        }
    }

    pub fn roles(self) -> impl Iterator<Item = ColorRole> {
        ColorRole::ALL
            .into_iter()
            .filter(move |r| r.group() == self)
    }
}

impl ColorRole {
    pub const ALL: [ColorRole; 42] = [
        ColorRole::Background,
        ColorRole::Panel,
        ColorRole::Card,
        ColorRole::CardBorder,
        ColorRole::Field,
        ColorRole::Accent,
        ColorRole::Text,
        ColorRole::SecondaryText,
        ColorRole::Heading,
        ColorRole::Link,
        ColorRole::Good,
        ColorRole::Warning,
        ColorRole::Bad,
        ColorRole::Chance,
        ColorRole::Credits,
        ColorRole::Resurgence,
        ColorRole::PrimeLegends,
        ColorRole::Common,
        ColorRole::Uncommon,
        ColorRole::Rare,
        ColorRole::Lith,
        ColorRole::Meso,
        ColorRole::Neo,
        ColorRole::Axi,
        ColorRole::Requiem,
        ColorRole::Omnia,
        ColorRole::Grineer,
        ColorRole::Corpus,
        ColorRole::Infested,
        ColorRole::Orokin,
        ColorRole::Murmur,
        ColorRole::Narmer,
        ColorRole::Scaldra,
        ColorRole::Techrot,
        ColorRole::WarmPhase,
        ColorRole::CoolPhase,
        ColorRole::PageArsenal,
        ColorRole::PageRelics,
        ColorRole::PageGameState,
        ColorRole::PageSearch,
        ColorRole::PageWiki,
        ColorRole::PageSettings,
    ];

    pub fn group(self) -> ColorGroup {
        use ColorRole::*;
        match self {
            Background | Panel | Card | CardBorder | Field | Accent | Text | SecondaryText
            | Heading | Link => ColorGroup::Interface,
            Good | Warning | Bad | Chance | Credits => ColorGroup::Emphasis,
            Resurgence | PrimeLegends => ColorGroup::Highlights,
            Common | Uncommon | Rare => ColorGroup::Rarities,
            Lith | Meso | Neo | Axi | Requiem | Omnia => ColorGroup::RelicTiers,
            Grineer | Corpus | Infested | Orokin | Murmur | Narmer | Scaldra | Techrot => {
                ColorGroup::Factions
            }
            WarmPhase | CoolPhase => ColorGroup::Cycles,
            PageArsenal | PageRelics | PageGameState | PageSearch | PageWiki | PageSettings => {
                ColorGroup::Pages
            }
        }
    }

    /// The name shown in Settings.
    pub fn label(self) -> &'static str {
        use ColorRole::*;
        match self {
            Background => "Page background",
            Panel => "Sidebar and bars",
            Card => "Cards",
            CardBorder => "Card borders",
            Field => "Input boxes",
            Accent => "Accent",
            Text => "Text",
            SecondaryText => "Secondary text",
            Heading => "Headings",
            Link => "Links",
            Good => "Good",
            Warning => "Warning",
            Bad => "Bad",
            Chance => "Drop chances",
            Credits => "Credits and prices",
            Resurgence => "Prime Resurgence",
            PrimeLegends => "Prime Legends",
            Common => "Common",
            Uncommon => "Uncommon",
            Rare => "Rare",
            Lith => "Lith",
            Meso => "Meso",
            Neo => "Neo",
            Axi => "Axi",
            Requiem => "Requiem",
            Omnia => "Omnia",
            Grineer => "Grineer",
            Corpus => "Corpus",
            Infested => "Infested",
            Orokin => "Orokin and Corrupted",
            Murmur => "The Murmur and Sentients",
            Narmer => "Narmer",
            Scaldra => "Scaldra",
            Techrot => "Techrot",
            WarmPhase => "Day, warm and Fass",
            CoolPhase => "Night, cold and Vome",
            PageArsenal => "Arsenal",
            PageRelics => "Relics",
            PageGameState => "Game state",
            PageSearch => "Search",
            PageWiki => "Wiki",
            PageSettings => "Settings",
        }
    }

    /// What it colors, for the tooltip in Settings.
    pub fn description(self) -> &'static str {
        use ColorRole::*;
        match self {
            Background => "Behind the pages",
            Panel => "The sidebar, the tab bars and the status bar",
            Card => "The boxes sections are drawn in, and pop-ups",
            CardBorder => "The outline of cards, and separator lines",
            Field => "Text boxes and progress bar tracks",
            Accent => {
                "The current tab and selection, switches that are on, and the chosen \
                 refinement in a relic's contents"
            }
            Text => "Most text",
            SecondaryText => "Notes, explanations and less important details",
            Heading => "Page and card titles",
            Link => "Clickable names and links",
            Good => "The ideal mission, things that are available, and success",
            Warning => "Countdowns under an hour, and problems that aren't errors",
            Bad => "Vaulted items and errors",
            Chance => "Drop chances, e.g. \"1.50% per reward\"",
            Credits => "Credit costs and trader prices",
            Resurgence => "Things in Varzia's current Prime Resurgence",
            PrimeLegends => "Primes that Prime Legends unvaulted for good",
            Common | Uncommon | Rare => "The rarity of a relic's rewards",
            Lith | Meso | Neo | Axi | Requiem | Omnia => "Relic tier names and fissure tiers",
            Grineer | Corpus | Infested | Orokin | Murmur | Narmer | Scaldra | Techrot => {
                "The enemy faction of fissures, missions and invasions"
            }
            WarmPhase => "Day on Earth and the Plains, warm on Orb Vallis, Fass on Deimos",
            CoolPhase => "Night on Earth and the Plains, cold on Orb Vallis, Vome on Deimos",
            PageArsenal | PageRelics | PageGameState | PageSearch | PageWiki | PageSettings => {
                "The page's icon in the sidebar, and its highlight while it's open"
            }
        }
    }

    /// The built-in color: one for dark mode and one for light mode, so it stays readable
    /// on either background.
    pub fn builtin(self, dark_mode: bool) -> Color32 {
        let (dark, light) = self.builtin_hex();
        let hex = if dark_mode { dark } else { light };
        parse_hex(hex).expect("built-in colors are valid")
    }

    /// (dark mode, light mode)
    fn builtin_hex(self) -> (&'static str, &'static str) {
        use ColorRole::*;
        match self {
            Background => ("#10131A", "#F3F5F9"),
            Panel => ("#0A0D13", "#E6EAF1"),
            Card => ("#181D28", "#FFFFFF"),
            CardBorder => ("#283042", "#D5DBE6"),
            Field => ("#0C0F16", "#EDF0F5"),
            Accent => ("#8B5CF6", "#6D4AE8"),
            Text => ("#E4E8F1", "#1C2230"),
            SecondaryText => ("#8C95A8", "#5B6577"),
            Heading => ("#C4B5FD", "#4C35C4"),
            Link => ("#60A5FA", "#1D63D8"),
            Good => ("#4ADE80", "#15803D"),
            Warning => ("#FB923C", "#C2410C"),
            Bad => ("#F87171", "#DC2626"),
            Chance => ("#F9A8D4", "#BE185D"),
            Credits => ("#E2C08D", "#8A6A1F"),
            Resurgence => ("#F2C254", "#9E6C08"),
            PrimeLegends => ("#00FFFF", "#00838F"),
            Common => ("#D08B5B", "#9A5B2E"),
            Uncommon => ("#C0C7D1", "#5F6B7A"),
            Rare => ("#F5C542", "#A87A00"),
            Lith => ("#8BC34A", "#558B2F"),
            Meso => ("#4FC3F7", "#0277BD"),
            Neo => ("#CE93D8", "#7B1FA2"),
            Axi => ("#FFB74D", "#E65100"),
            Requiem => ("#EF5350", "#C62828"),
            Omnia => ("#E0E0E0", "#455A64"),
            Grineer => ("#E57373", "#C62828"),
            Corpus => ("#64B5F6", "#1565C0"),
            Infested => ("#9CCC65", "#558B2F"),
            Orokin => ("#FFD54F", "#A67C00"),
            Murmur => ("#B39DDB", "#5E35B1"),
            Narmer => ("#F48FB1", "#AD1457"),
            Scaldra => ("#FF8A65", "#D84315"),
            Techrot => ("#80CBC4", "#00796B"),
            WarmPhase => ("#FFCA28", "#B26A00"),
            CoolPhase => ("#7986CB", "#3949AB"),
            PageArsenal => ("#F2C254", "#B7791F"),
            PageRelics => ("#4FC3F7", "#0277BD"),
            PageGameState => ("#4ADE80", "#15803D"),
            PageSearch => ("#F472B6", "#BE185D"),
            PageWiki => ("#A78BFA", "#6D28D9"),
            PageSettings => ("#94A3B8", "#475569"),
        }
    }

    /// The user's saved color for this role ("#RRGGBB"), `None` for the built-in one.
    pub fn choice(self, colors: &ColorChoices) -> &Option<String> {
        use ColorRole::*;
        match self {
            Background => &colors.background,
            Panel => &colors.panel,
            Card => &colors.card,
            CardBorder => &colors.card_border,
            Field => &colors.field,
            Accent => &colors.accent,
            Text => &colors.text,
            SecondaryText => &colors.secondary_text,
            Heading => &colors.heading,
            Link => &colors.link,
            Good => &colors.good,
            Warning => &colors.warning,
            Bad => &colors.bad,
            Chance => &colors.chance,
            Credits => &colors.credits,
            Resurgence => &colors.resurgence,
            PrimeLegends => &colors.prime_legends,
            Common => &colors.common,
            Uncommon => &colors.uncommon,
            Rare => &colors.rare,
            Lith => &colors.lith,
            Meso => &colors.meso,
            Neo => &colors.neo,
            Axi => &colors.axi,
            Requiem => &colors.requiem,
            Omnia => &colors.omnia,
            Grineer => &colors.grineer,
            Corpus => &colors.corpus,
            Infested => &colors.infested,
            Orokin => &colors.orokin,
            Murmur => &colors.murmur,
            Narmer => &colors.narmer,
            Scaldra => &colors.scaldra,
            Techrot => &colors.techrot,
            WarmPhase => &colors.warm_phase,
            CoolPhase => &colors.cool_phase,
            PageArsenal => &colors.page_arsenal,
            PageRelics => &colors.page_relics,
            PageGameState => &colors.page_game_state,
            PageSearch => &colors.page_search,
            PageWiki => &colors.page_wiki,
            PageSettings => &colors.page_settings,
        }
    }

    /// The saved color for Settings to change.
    pub fn choice_mut(self, colors: &mut ColorChoices) -> &mut Option<String> {
        use ColorRole::*;
        match self {
            Background => &mut colors.background,
            Panel => &mut colors.panel,
            Card => &mut colors.card,
            CardBorder => &mut colors.card_border,
            Field => &mut colors.field,
            Accent => &mut colors.accent,
            Text => &mut colors.text,
            SecondaryText => &mut colors.secondary_text,
            Heading => &mut colors.heading,
            Link => &mut colors.link,
            Good => &mut colors.good,
            Warning => &mut colors.warning,
            Bad => &mut colors.bad,
            Chance => &mut colors.chance,
            Credits => &mut colors.credits,
            Resurgence => &mut colors.resurgence,
            PrimeLegends => &mut colors.prime_legends,
            Common => &mut colors.common,
            Uncommon => &mut colors.uncommon,
            Rare => &mut colors.rare,
            Lith => &mut colors.lith,
            Meso => &mut colors.meso,
            Neo => &mut colors.neo,
            Axi => &mut colors.axi,
            Requiem => &mut colors.requiem,
            Omnia => &mut colors.omnia,
            Grineer => &mut colors.grineer,
            Corpus => &mut colors.corpus,
            Infested => &mut colors.infested,
            Orokin => &mut colors.orokin,
            Murmur => &mut colors.murmur,
            Narmer => &mut colors.narmer,
            Scaldra => &mut colors.scaldra,
            Techrot => &mut colors.techrot,
            WarmPhase => &mut colors.warm_phase,
            CoolPhase => &mut colors.cool_phase,
            PageArsenal => &mut colors.page_arsenal,
            PageRelics => &mut colors.page_relics,
            PageGameState => &mut colors.page_game_state,
            PageSearch => &mut colors.page_search,
            PageWiki => &mut colors.page_wiki,
            PageSettings => &mut colors.page_settings,
        }
    }

    fn index(self) -> usize {
        ColorRole::ALL
            .iter()
            .position(|&r| r == self)
            .expect("every role is in ALL")
    }
}

// ---- The colors in use ------------------------------------------------------------------

/// Every role's color for the current theme, worked out once per frame by [`apply`].
#[derive(Clone, PartialEq)]
struct Palette {
    dark_mode: bool,
    /// Indexed like [`ColorRole::ALL`].
    colors: Vec<Color32>,
}

impl Palette {
    fn new(prefs: &Preferences) -> Self {
        let dark_mode = !prefs.light_mode;
        let colors = ColorRole::ALL
            .iter()
            .map(|role| {
                role.choice(&prefs.colors)
                    .as_deref()
                    .and_then(parse_hex)
                    .unwrap_or_else(|| role.builtin(dark_mode))
            })
            .collect();
        Self { dark_mode, colors }
    }

    fn get(&self, role: ColorRole) -> Color32 {
        self.colors[role.index()]
    }
}

fn palette_id() -> Id {
    Id::unique("relicview_palette")
}

/// Apply the saved theme and colors. Call once per frame, before drawing. The egui style
/// is only rebuilt when a color or the theme changed.
pub fn apply(ctx: &egui::Context, prefs: &Preferences) {
    let theme = if prefs.light_mode {
        Theme::Light
    } else {
        Theme::Dark
    };
    if ctx.theme() != theme {
        ctx.set_theme(theme);
    }
    let palette = Palette::new(prefs);
    let current = ctx.data(|d| d.get_temp::<Arc<Palette>>(palette_id()));
    if current.as_deref() == Some(&palette) {
        return;
    }
    ctx.style_mut_of(theme, |style| style_from(style, &palette));
    ctx.data_mut(|d| d.insert_temp(palette_id(), Arc::new(palette)));
}

/// The color for `role`, the user's own or the built-in one.
pub fn color(ui: &egui::Ui, role: ColorRole) -> Color32 {
    color_in(ui.ctx(), role)
}

/// [`color`] for code that has a context but no `Ui`.
pub fn color_in(ctx: &egui::Context, role: ColorRole) -> Color32 {
    match ctx.data(|d| d.get_temp::<Arc<Palette>>(palette_id())) {
        Some(palette) => palette.get(role),
        None => role.builtin(ctx.global_style().visuals.dark_mode),
    }
}

/// Color for things in the current Prime Resurgence.
pub fn resurgence(ui: &egui::Ui) -> Color32 {
    color(ui, ColorRole::Resurgence)
}

/// Color for Prime Legends Primes.
pub fn prime_legends(ui: &egui::Ui) -> Color32 {
    color(ui, ColorRole::PrimeLegends)
}

/// The color for a relic reward rarity ("Common", "Uncommon", "Rare").
pub fn rarity(ui: &egui::Ui, rarity: &str) -> Option<Color32> {
    let role = match rarity.trim().to_ascii_lowercase().as_str() {
        "common" => ColorRole::Common,
        "uncommon" => ColorRole::Uncommon,
        "rare" | "legendary" => ColorRole::Rare,
        _ => return None,
    };
    Some(color(ui, role))
}

/// The color for a relic tier, from a tier name or a relic name: "Axi", "Axi A25 Relic".
pub fn tier(ui: &egui::Ui, name: &str) -> Option<Color32> {
    let first_word = name.split_whitespace().next()?.to_ascii_lowercase();
    let role = match first_word.as_str() {
        "lith" => ColorRole::Lith,
        "meso" => ColorRole::Meso,
        "neo" => ColorRole::Neo,
        "axi" => ColorRole::Axi,
        "requiem" => ColorRole::Requiem,
        "omnia" => ColorRole::Omnia,
        _ => return None,
    };
    Some(color(ui, role))
}

/// The color for an enemy faction as the world state names it ("Grineer", "The Murmur",
/// "Corrupted"). Factions without a color of their own give `None`.
pub fn faction(ui: &egui::Ui, faction: &str) -> Option<Color32> {
    let name = faction.to_ascii_lowercase();
    let role = if name.contains("grineer") {
        ColorRole::Grineer
    } else if name.contains("corpus") {
        ColorRole::Corpus
    } else if name.contains("infest") {
        ColorRole::Infested
    } else if name.contains("orokin") || name.contains("corrupted") {
        ColorRole::Orokin
    } else if name.contains("murmur") || name.contains("sentient") {
        ColorRole::Murmur
    } else if name.contains("narmer") {
        ColorRole::Narmer
    } else if name.contains("scaldra") {
        ColorRole::Scaldra
    } else if name.contains("techrot") {
        ColorRole::Techrot
    } else {
        return None;
    };
    Some(color(ui, role))
}

/// The color for a day and night cycle's state ("Day", "Cold", "Fass", or the Zariman's
/// faction in control). States without a color of their own give `None`.
pub fn cycle_state(ui: &egui::Ui, state: &str) -> Option<Color32> {
    match state.trim().to_ascii_lowercase().as_str() {
        "day" | "warm" | "fass" => Some(color(ui, ColorRole::WarmPhase)),
        "night" | "cold" | "vome" => Some(color(ui, ColorRole::CoolPhase)),
        other => faction(ui, other),
    }
}

/// The color for a countdown to `at`: the warning color under an hour, the text color
/// otherwise (so it stands out from the secondary-colored date before it).
pub fn countdown(ui: &egui::Ui, now: Timestamp, at: Timestamp) -> Color32 {
    let seconds_left = at.duration_since(now).as_secs();
    if seconds_left < 3600 {
        color(ui, ColorRole::Warning)
    } else {
        color(ui, ColorRole::Text)
    }
}

// ---- Shared pieces --------------------------------------------------------------------

/// Text size of card titles.
pub const CARD_TITLE_SIZE: f32 = 18.0;
/// Text size of page titles.
pub const PAGE_TITLE_SIZE: f32 = 24.0;
const CARD_RADIUS: u8 = 10;

/// A card: a filled, rounded, outlined box around one section.
pub fn card_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(color(ui, ColorRole::Card))
        .stroke(Stroke::new(1.0, color(ui, ColorRole::CardBorder)))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(12))
}

/// Draw `body` in a full-width card, with a gap below it.
pub fn card<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let inner = card_frame(ui)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui)
        })
        .inner;
    ui.add_space(10.0);
    inner
}

/// An error message, in the error color.
pub fn error_label(ui: &mut egui::Ui, text: impl Into<RichText>) -> egui::Response {
    ui.colored_label(ui.visuals().error_fg_color, text)
}

/// The disclaimer shown once Warframe has been patched since this version of RelicView was
/// built.
pub fn outdated_note(ui: &mut egui::Ui) {
    ui.colored_label(
        color(ui, ColorRole::Warning),
        "Information may not be up to date, Warframe has released a patch since the wiki \
         was last pulled",
    );
}

/// A card's title, in the heading color.
pub fn card_title(ui: &egui::Ui, title: &str) -> RichText {
    RichText::new(title)
        .size(CARD_TITLE_SIZE)
        .color(color(ui, ColorRole::Heading))
}

/// A page's title text: large, bold and in the heading color.
pub fn page_title_text(ui: &egui::Ui, title: impl Into<String>) -> RichText {
    RichText::new(title)
        .size(PAGE_TITLE_SIZE)
        .strong()
        .color(color(ui, ColorRole::Heading))
}

/// The frame of the sidebar, tab bars and status bar.
pub fn bar_frame(ui: &egui::Ui, margin: Margin) -> egui::Frame {
    egui::Frame::new()
        .fill(color(ui, ColorRole::Panel))
        .inner_margin(margin)
}

/// Text size of [`badge`]s.
const BADGE_TEXT_SIZE: f32 = 12.5;

/// A small colored label on a tinted, rounded background, e.g. "Vaulted". Drawn by hand
/// so it keeps its own height in a row with taller things (a frame would stretch).
pub fn badge(ui: &mut egui::Ui, text: &str, tint: Color32) -> egui::Response {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), FontId::proportional(BADGE_TEXT_SIZE), tint);
    let padding = egui::vec2(7.0, 2.0);
    let size = galley.size() + 2.0 * padding;
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(5), tint.gamma_multiply(0.18));
        painter.galley(rect.min + padding, galley, tint);
    }
    response
}

// ---- The egui style -------------------------------------------------------------------

/// `a` moved `amount` (0 to 1) of the way to `b`.
fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * amount).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// Black or white, whichever reads better on `background`.
fn text_on(background: Color32) -> Color32 {
    let luminance = 0.299 * background.r() as f32
        + 0.587 * background.g() as f32
        + 0.114 * background.b() as f32;
    if luminance > 150.0 {
        Color32::from_rgb(20, 20, 28)
    } else {
        Color32::WHITE
    }
}

/// Rounded corners, roomier spacing, and every color from the palette.
fn style_from(style: &mut egui::Style, palette: &Palette) {
    use ColorRole::*;
    let get = |role| palette.get(role);
    let card = get(Card);
    let text = get(Text);
    let accent = get(Accent);
    let border = get(CardBorder);

    let v = &mut style.visuals;
    v.dark_mode = palette.dark_mode;
    v.panel_fill = get(Background);
    v.window_fill = card;
    v.window_stroke = Stroke::new(1.0, border);
    v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(if palette.dark_mode { 110 } else { 40 }),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(if palette.dark_mode { 90 } else { 30 }),
    };
    v.extreme_bg_color = get(Field);
    v.text_edit_bg_color = Some(get(Field));
    v.faint_bg_color = mix(card, text, 0.035);
    v.hyperlink_color = get(Link);
    v.warn_fg_color = get(Warning);
    v.error_fg_color = get(Bad);
    v.weak_text_color = Some(get(SecondaryText));
    v.override_text_color = None;
    v.selection.bg_fill = mix(card, accent, 0.75);
    v.selection.stroke = Stroke::new(1.0, text_on(mix(card, accent, 0.75)));

    let rounding = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = card;
    w.noninteractive.weak_bg_fill = card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, text);
    w.noninteractive.corner_radius = rounding;

    let button = mix(card, text, 0.09);
    w.inactive.bg_fill = button;
    w.inactive.weak_bg_fill = button;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, text);
    w.inactive.corner_radius = rounding;

    let hovered = mix(card, accent, 0.30);
    w.hovered.bg_fill = hovered;
    w.hovered.weak_bg_fill = hovered;
    w.hovered.bg_stroke = Stroke::new(1.0, mix(card, accent, 0.6));
    w.hovered.fg_stroke = Stroke::new(1.5, text);
    w.hovered.corner_radius = rounding;

    let pressed = mix(card, accent, 0.55);
    w.active.bg_fill = pressed;
    w.active.weak_bg_fill = pressed;
    w.active.bg_stroke = Stroke::new(1.0, accent);
    w.active.fg_stroke = Stroke::new(2.0, text_on(pressed));
    w.active.corner_radius = rounding;

    w.open.bg_fill = hovered;
    w.open.weak_bg_fill = hovered;
    w.open.bg_stroke = Stroke::new(1.0, mix(card, accent, 0.6));
    w.open.fg_stroke = Stroke::new(1.0, text);
    w.open.corner_radius = rounding;

    let s = &mut style.spacing;
    s.item_spacing = egui::vec2(8.0, 6.0);
    s.button_padding = egui::vec2(10.0, 4.0);
    s.menu_margin = Margin::same(8);
    s.window_margin = Margin::same(12);
    s.interact_size.y = 22.0;

    style.text_styles.insert(
        TextStyle::Heading,
        FontId::proportional(PAGE_TITLE_SIZE - 2.0),
    );
}

// ---- Hex colors -----------------------------------------------------------------------

/// "#F2C254", "f2c254" or " #f2c254 " -> the color. Exactly six hex digits.
pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim();
    let digits = s.strip_prefix('#').unwrap_or(s);
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// Color -> "#F2C254".
pub fn to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let gold = ColorRole::Resurgence.builtin(true);
        assert_eq!(to_hex(gold), "#F2C254");
        assert_eq!(parse_hex("#F2C254"), Some(gold));
        assert_eq!(parse_hex(" f2c254 "), Some(gold));
        for bad in ["", "#F2C25", "#F2C2545", "#GGGGGG", "F2 C254", "#F2C254FF"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn every_role_has_a_group_and_valid_built_in_colors() {
        for role in ColorRole::ALL {
            assert!(ColorGroup::ALL.contains(&role.group()));
            role.builtin(true);
            role.builtin(false);
        }
        let grouped: usize = ColorGroup::ALL.iter().map(|g| g.roles().count()).sum();
        assert_eq!(grouped, ColorRole::ALL.len());
    }

    #[test]
    fn a_saved_color_replaces_the_built_in_one() {
        let mut prefs = Preferences::default();
        *ColorRole::Grineer.choice_mut(&mut prefs.colors) = Some("#010203".into());
        let palette = Palette::new(&prefs);
        assert_eq!(palette.get(ColorRole::Grineer), Color32::from_rgb(1, 2, 3));
        assert_eq!(
            palette.get(ColorRole::Corpus),
            ColorRole::Corpus.builtin(true)
        );
        // A bad saved color falls back to the built-in one.
        *ColorRole::Corpus.choice_mut(&mut prefs.colors) = Some("blue".into());
        assert_eq!(
            Palette::new(&prefs).get(ColorRole::Corpus),
            ColorRole::Corpus.builtin(true)
        );
    }

    #[test]
    fn every_role_has_its_own_saved_color() {
        let mut colors = ColorChoices::default();
        for (i, role) in ColorRole::ALL.into_iter().enumerate() {
            *role.choice_mut(&mut colors) = Some(format!("#0000{i:02X}"));
        }
        for (i, role) in ColorRole::ALL.into_iter().enumerate() {
            assert_eq!(
                role.choice(&colors).as_deref(),
                Some(format!("#0000{i:02X}").as_str())
            );
        }
    }
}
