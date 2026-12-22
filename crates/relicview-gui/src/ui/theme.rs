//! Shared colours.

use eframe::egui::{Color32, Visuals};

/// Gold, for things in the current Prime Resurgence. Brighter on dark backgrounds,
/// deeper on light ones so it stays readable.
pub fn gold(visuals: &Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_rgb(242, 194, 84)
    } else {
        Color32::from_rgb(158, 108, 8)
    }
}
