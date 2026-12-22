//! The "Refinement" and "Players" dropdowns shown on pages with relic drop chances.
//!
//! The choices are saved preferences ([`ChanceSettings`]) shared by all pages: changing
//! one on a page changes it everywhere. The squad maths is in [`relicview_core::squad`].

use eframe::egui;
use relicview_core::squad::{MAX_PLAYERS, MIN_PLAYERS};
use relicview_core::{ChanceSettings, Refinement};

const PLAYERS_EXPLANATION: &str = "Drop chances are shown for a squad where every player \
    opens the same relic at the same refinement (a \"radshare\"). Each player may pick any \
    reward revealed in the squad, so the chance is that at least one relic reveals the item.";

const REFINEMENT_EXPLANATION: &str = "The refinement everyone opens their relic at. \
    Refining with Void Traces makes the Uncommon and Rare items more likely.";

/// Draw "Refinement [Intact ▾]  Players [4 ▾]" at the right end of the current row.
/// `id` must differ between pages.
pub fn show_at_right(ui: &mut egui::Ui, id: &str, chances: &mut ChanceSettings) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // Right to left: the first widget added is the rightmost, so each dropdown comes
        // before its label, and Players before Refinement.
        players_dropdown(ui, id, &mut chances.squad_size);
        ui.label("Players").on_hover_text(PLAYERS_EXPLANATION);
        ui.add_space(8.0);
        refinement_dropdown(ui, id, &mut chances.refinement);
        ui.label("Refinement").on_hover_text(REFINEMENT_EXPLANATION);
    });
}

/// Draw only "Players [4 ▾]" at the right end of the current row, for pages that list
/// every refinement anyway.
pub fn show_players_at_right(ui: &mut egui::Ui, id: &str, players: &mut u8) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        players_dropdown(ui, id, players);
        ui.label("Players").on_hover_text(PLAYERS_EXPLANATION);
    });
}

fn players_dropdown(ui: &mut egui::Ui, id: &str, players: &mut u8) {
    egui::ComboBox::from_id_salt(("squad_size", id))
        .selected_text(players.to_string())
        .width(40.0)
        .show_ui(ui, |ui| {
            for count in MIN_PLAYERS..=MAX_PLAYERS {
                ui.selectable_value(players, count, count.to_string());
            }
        })
        .response
        .on_hover_text(PLAYERS_EXPLANATION);
}

fn refinement_dropdown(ui: &mut egui::Ui, id: &str, refinement: &mut Refinement) {
    egui::ComboBox::from_id_salt(("refinement", id))
        .selected_text(refinement.name())
        .width(95.0)
        .show_ui(ui, |ui| {
            for choice in Refinement::ALL {
                ui.selectable_value(refinement, choice, choice.name());
            }
        })
        .response
        .on_hover_text(REFINEMENT_EXPLANATION);
}

/// A short note for under tables, e.g. "Chances for 4 players opening the same relic."
pub fn squad_note(players: u8) -> String {
    if players == 1 {
        "Chances for opening one relic solo.".to_owned()
    } else {
        format!("Chances for {players} players opening the same relic.")
    }
}

/// Like [`squad_note`] but naming the refinement, e.g. "Chances for 4 players opening
/// the same relic at Radiant."
pub fn chances_note(chances: &ChanceSettings) -> String {
    let refinement = chances.refinement.name();
    if chances.players() == 1 {
        format!("Chances for opening one relic solo at {refinement}.")
    } else {
        format!(
            "Chances for {} players opening the same relic at {refinement}.",
            chances.players()
        )
    }
}
