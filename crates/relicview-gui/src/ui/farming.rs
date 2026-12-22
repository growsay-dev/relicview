//! How a suggested place to farm a resource is shown: on Prime parts and on the
//! Wiki's resource pages.

use eframe::egui;
use relicview_core::ResourceSpot;

use super::format;

/// Why Survival is suggested first, for tooltips.
const SURVIVAL_NOTE: &str =
    " Survival lasts as long as you like, so you can farm as much as you need.";

/// One suggested place to farm `resource`, with why in the tooltip.
pub fn resource_spot(ui: &mut egui::Ui, spot: &ResourceSpot, resource: &str) {
    match spot {
        ResourceSpot::DarkSector(d) => {
            let text = format!(
                "{} (+{}% resources)",
                format::dark_sector(d),
                d.resource_bonus
            );
            let mut why = format!(
                "Every mission on {} drops {resource} from enemies and containers, and this \
                 Dark Sector adds {}% to resource drop chance. Enemies are {}.",
                d.planet,
                d.resource_bonus,
                format::levels(d.levels)
            );
            if d.game_mode == "Survival" {
                why.push_str(SURVIVAL_NOTE);
            }
            ui.label(text).on_hover_text(why);
        }
        ResourceSpot::Planet(m) => {
            let text = format!(
                "{} ({})",
                format::planet_mission(m),
                format::levels(m.levels)
            );
            let mut why = format!(
                "Every mission on {} drops {resource} from enemies and containers. None of \
                 its planets has a Dark Sector that fits, so this is the mission there with \
                 the lowest enemy levels, Survival first.",
                m.planet
            );
            if m.game_mode == "Survival" {
                why.push_str(SURVIVAL_NOTE);
            }
            ui.label(text).on_hover_text(why);
        }
        ResourceSpot::Reward(m) => {
            let text = format!(
                "{} ({} per reward)",
                format::resource_mission(m),
                format::percent(m.chance)
            );
            ui.label(text)
                .on_hover_text(format::rotation_hint(&m.game_mode, m.rotation.as_deref()));
        }
    }
}
