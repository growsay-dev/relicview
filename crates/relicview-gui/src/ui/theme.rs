//! Light/dark theme and the highlight colors (Prime Resurgence, Prime Legends).

use eframe::egui::{self, Color32, Id, Theme};
use relicview_core::Preferences;

/// Things shown in their own color. Each has an automatic color per theme, which the
/// user can replace with their own in Settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Highlight {
    /// In Varzia's current Prime Resurgence rotation (gold).
    Resurgence,
    /// Permanently unvaulted by Prime Legends (cyan).
    PrimeLegends,
}

impl Highlight {
    pub const ALL: [Highlight; 2] = [Highlight::Resurgence, Highlight::PrimeLegends];

    /// Name shown in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Highlight::Resurgence => "Prime Resurgence",
            Highlight::PrimeLegends => "Prime Legends",
        }
    }

    /// The automatic color: brighter on dark backgrounds and deeper on light ones, so it
    /// stays readable.
    pub fn auto_color(self, dark_mode: bool) -> Color32 {
        match (self, dark_mode) {
            (Highlight::Resurgence, true) => Color32::from_rgb(242, 194, 84), // #F2C254 gold
            (Highlight::Resurgence, false) => Color32::from_rgb(158, 108, 8), // #9E6C08
            (Highlight::PrimeLegends, true) => Color32::from_rgb(0, 255, 255), // #00FFFF cyan
            (Highlight::PrimeLegends, false) => Color32::from_rgb(0, 131, 143), // #00838F
        }
    }

    /// The saved custom color, or `None` when "Automatic" is checked (or the saved color
    /// isn't valid).
    fn saved_custom_color(self, prefs: &Preferences) -> Option<Color32> {
        let (auto, custom_hex) = match self {
            Highlight::Resurgence => (prefs.resurgence_color_auto, &prefs.resurgence_color),
            Highlight::PrimeLegends => (prefs.prime_legends_color_auto, &prefs.prime_legends_color),
        };
        if auto {
            None
        } else {
            custom_hex.as_deref().and_then(parse_hex)
        }
    }

    /// The saved "Automatic" checkbox and custom color for this highlight, for Settings to
    /// edit.
    pub fn saved_choice(self, prefs: &mut Preferences) -> (&mut bool, &mut Option<String>) {
        match self {
            Highlight::Resurgence => (
                &mut prefs.resurgence_color_auto,
                &mut prefs.resurgence_color,
            ),
            Highlight::PrimeLegends => (
                &mut prefs.prime_legends_color_auto,
                &mut prefs.prime_legends_color,
            ),
        }
    }

    /// Where [`apply`] keeps the custom color (if any) for drawing code to read.
    fn custom_color_id(self) -> Id {
        Id::unique(("relicview_highlight_color", self as u8))
    }
}

/// Apply the saved theme and colors. Call once per frame, before drawing.
pub fn apply(ctx: &egui::Context, prefs: &Preferences) {
    let theme = if prefs.light_mode {
        Theme::Light
    } else {
        Theme::Dark
    };
    if ctx.theme() != theme {
        ctx.set_theme(theme);
    }
    for highlight in Highlight::ALL {
        let custom = highlight.saved_custom_color(prefs);
        ctx.data_mut(|d| d.insert_temp(highlight.custom_color_id(), custom));
    }
}

/// The color to draw `highlight` in: the user's custom color, or the automatic one for
/// the current theme.
pub fn color(ui: &egui::Ui, highlight: Highlight) -> Color32 {
    ui.ctx()
        .data(|d| d.get_temp::<Option<Color32>>(highlight.custom_color_id()))
        .flatten()
        .unwrap_or_else(|| highlight.auto_color(ui.visuals().dark_mode))
}

/// Color for things in the current Prime Resurgence.
pub fn resurgence(ui: &egui::Ui) -> Color32 {
    color(ui, Highlight::Resurgence)
}

/// Color for Prime Legends warframes.
pub fn prime_legends(ui: &egui::Ui) -> Color32 {
    color(ui, Highlight::PrimeLegends)
}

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
        let gold = Highlight::Resurgence.auto_color(true);
        assert_eq!(to_hex(gold), "#F2C254");
        assert_eq!(parse_hex("#F2C254"), Some(gold));
        assert_eq!(parse_hex(" f2c254 "), Some(gold));
        let cyan = Highlight::PrimeLegends.auto_color(true);
        assert_eq!(to_hex(cyan), "#00FFFF");
        for bad in ["", "#F2C25", "#F2C2545", "#GGGGGG", "F2 C254", "#F2C254FF"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
    }
}
