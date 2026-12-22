//! Light/dark theme and the Prime Resurgence highlight colour.

use eframe::egui::{self, Color32, Id, Theme, Visuals};
use relicview_core::Preferences;

/// The automatic Prime Resurgence colour: gold, brighter on dark backgrounds and deeper on
/// light ones so it stays readable.
pub fn auto_gold(dark_mode: bool) -> Color32 {
    if dark_mode {
        Color32::from_rgb(242, 194, 84) // #F2C254
    } else {
        Color32::from_rgb(158, 108, 8) // #9E6C08
    }
}

fn custom_color_id() -> Id {
    Id::unique("relicview_resurgence_color")
}

/// Apply the saved theme and colour. Call once per frame, before drawing.
pub fn apply(ctx: &egui::Context, prefs: &Preferences) {
    let theme = if prefs.light_mode {
        Theme::Light
    } else {
        Theme::Dark
    };
    if ctx.theme() != theme {
        ctx.set_theme(theme);
    }
    let custom = if prefs.resurgence_color_auto {
        None
    } else {
        prefs.resurgence_color.as_deref().and_then(parse_hex)
    };
    ctx.data_mut(|d| d.insert_temp(custom_color_id(), custom));
}

/// Colour for things in the current Prime Resurgence: the user's custom colour, or the
/// automatic gold for the current theme.
pub fn resurgence(ui: &egui::Ui) -> Color32 {
    ui.ctx()
        .data(|d| d.get_temp::<Option<Color32>>(custom_color_id()))
        .flatten()
        .unwrap_or_else(|| auto_for(ui.visuals()))
}

fn auto_for(visuals: &Visuals) -> Color32 {
    auto_gold(visuals.dark_mode)
}

/// "#F2C254", "f2c254" or " #f2c254 " -> the colour. Exactly six hex digits.
pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim();
    let digits = s.strip_prefix('#').unwrap_or(s);
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// Colour -> "#F2C254".
pub fn to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let gold = auto_gold(true);
        assert_eq!(to_hex(gold), "#F2C254");
        assert_eq!(parse_hex("#F2C254"), Some(gold));
        assert_eq!(parse_hex(" f2c254 "), Some(gold));
        for bad in ["", "#F2C25", "#F2C2545", "#GGGGGG", "F2 C254", "#F2C254FF"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
    }
}
