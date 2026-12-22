//! Preferences (saved in the database) and drop-data controls.

use eframe::egui;
use relicview_core::Preferences;

use super::DataState;

/// What the user did on this page this frame.
pub enum SettingsAction {
    None,
    PreferencesChanged,
    Refresh { force: bool },
}

pub fn show(
    ui: &mut egui::Ui,
    prefs: &mut Preferences,
    mission_types: &[String],
    data: &DataState,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Settings");
        ui.add_space(8.0);

        ui.strong("Preferred mission types");
        ui.label(
            "Pick the mission types you like to run. Each warframe part then shows a \
             \"preferred\" mission from these types next to the ideal one from any type.",
        );
        ui.add_space(4.0);
        if mission_types.is_empty() {
            ui.weak("Mission types appear once drop data has been downloaded.");
        } else {
            let columns = 3;
            egui::Grid::new("mission_types")
                .num_columns(columns)
                .spacing([24.0, 4.0])
                .show(ui, |ui| {
                    for (i, t) in mission_types.iter().enumerate() {
                        let mut on = prefs.mission_types.contains(t);
                        if ui.checkbox(&mut on, t).changed() {
                            if on {
                                prefs.mission_types.insert(t.clone());
                            } else {
                                prefs.mission_types.remove(t);
                            }
                            action = SettingsAction::PreferencesChanged;
                        }
                        if (i + 1) % columns == 0 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(4.0);
            if ui
                .add_enabled(
                    !prefs.mission_types.is_empty(),
                    egui::Button::new("Clear all"),
                )
                .clicked()
            {
                prefs.mission_types.clear();
                action = SettingsAction::PreferencesChanged;
            }
        }

        ui.add_space(16.0);
        ui.separator();
        ui.strong("Drop data");
        match &data.info {
            Some(info) => ui.label(format!(
                "Drop tables last changed {} (version {}).",
                info.modified_date(),
                &info.hash[..info.hash.len().min(8)]
            )),
            None => ui.label("Not downloaded yet."),
        };
        ui.label("RelicView checks for new drop tables every time it starts.");
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!data.refreshing, |ui| {
                if ui.button("Check for updates").clicked() {
                    action = SettingsAction::Refresh { force: false };
                }
                if ui
                    .button("Re-download")
                    .on_hover_text("Download even if nothing changed")
                    .clicked()
                {
                    action = SettingsAction::Refresh { force: true };
                }
            });
            if data.refreshing {
                ui.spinner();
            }
        });
    });
    action
}
