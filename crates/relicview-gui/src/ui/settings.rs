//! Preferences (saved in the database) and drop-data controls.

use eframe::egui::{self, RichText};
use relicview_core::Preferences;

use super::DataState;
use super::theme;

/// What the user did on this page this frame.
pub enum SettingsAction {
    None,
    PreferencesChanged,
    Refresh { force: bool },
}

/// State the Settings page keeps between frames.
#[derive(Default)]
pub struct SettingsPage {
    /// What's typed in the colour box; saved only once it's a valid colour.
    hex: String,
    /// `hex` has been filled in from the preferences.
    hex_loaded: bool,
}

impl SettingsPage {
    /// Saved preferences arrived: show their colour, not the defaults'.
    pub fn on_preferences_loaded(&mut self) {
        self.hex_loaded = false;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        prefs: &mut Preferences,
        mission_types: &[String],
        data: &DataState,
    ) -> SettingsAction {
        show(ui, prefs, mission_types, data, self)
    }

    fn theme_section(&mut self, ui: &mut egui::Ui, prefs: &mut Preferences) -> bool {
        let mut changed = false;
        ui.strong("Theme");
        egui::Grid::new("theme")
            .num_columns(2)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                ui.label("Background");
                ui.horizontal(|ui| {
                    ui.label("Dark");
                    changed |= toggle_switch(ui, &mut prefs.light_mode)
                        .on_hover_text("Switch between dark and light mode")
                        .changed();
                    ui.label("Light");
                });
                ui.end_row();

                ui.label("Prime Resurgence colour");
                ui.horizontal(|ui| {
                    // The automatic colour depends on the theme, which may have just changed.
                    let auto_hex = theme::to_hex(theme::auto_gold(!prefs.light_mode));
                    if !self.hex_loaded {
                        self.hex = prefs.resurgence_color.clone().unwrap_or(auto_hex.clone());
                        self.hex_loaded = true;
                    }
                    if ui
                        .checkbox(&mut prefs.resurgence_color_auto, "Automatic")
                        .on_hover_text("Use the built-in gold, adjusted for light or dark mode")
                        .changed()
                    {
                        if !prefs.resurgence_color_auto {
                            // Start the custom colour from the one currently shown.
                            let start = prefs.resurgence_color.clone().unwrap_or(auto_hex.clone());
                            self.hex = start.clone();
                            prefs.resurgence_color = Some(start);
                        }
                        changed = true;
                    }

                    let auto = prefs.resurgence_color_auto;
                    let mut shown = if auto {
                        auto_hex.clone()
                    } else {
                        self.hex.clone()
                    };
                    let edit = ui.add_enabled(
                        !auto,
                        egui::TextEdit::singleline(&mut shown)
                            .char_limit(7)
                            .desired_width(72.0)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("#RRGGBB"),
                    );
                    let valid = theme::parse_hex(&shown);
                    if !auto && edit.changed() {
                        self.hex = shown;
                        if let Some(c) = valid {
                            prefs.resurgence_color = Some(theme::to_hex(c));
                            changed = true;
                        }
                    }

                    // Swatch: the colour that is (or would be) used.
                    let preview = valid.unwrap_or_else(|| theme::resurgence(ui));
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, preview);
                    ui.painter().rect_stroke(
                        rect,
                        3.0,
                        ui.visuals().widgets.noninteractive.bg_stroke,
                        egui::StrokeKind::Inside,
                    );
                    if !auto && valid.is_none() {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            "Use a hex colour like #F2C254",
                        );
                    }
                });
                ui.end_row();
            });
        ui.horizontal(|ui| {
            ui.weak("Preview:");
            ui.label(RichText::new("Sevagoth Prime").color(theme::resurgence(ui)));
        });
        changed
    }
}

/// An on/off switch, like a phone settings toggle. `true` = knob on the right.
fn toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = ui.spacing().interact_size.y * egui::vec2(2.0, 1.0);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, "Light mode")
    });
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let visuals = ui.style().interact_selectable(&response, *on);
        let rect = rect.expand(visuals.expansion);
        let radius = 0.5 * rect.height();
        ui.painter().rect(
            rect,
            radius,
            visuals.bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        ui.painter().circle(
            egui::pos2(x, rect.center().y),
            0.75 * radius,
            visuals.fg_stroke.color,
            visuals.fg_stroke,
        );
    }
    response
}

fn show(
    ui: &mut egui::Ui,
    prefs: &mut Preferences,
    mission_types: &[String],
    data: &DataState,
    page: &mut SettingsPage,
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
        if page.theme_section(ui, prefs) {
            action = SettingsAction::PreferencesChanged;
        }

        ui.add_space(16.0);
        ui.separator();
        ui.strong("Drop data");
        match &data.info {
            Some(info) => ui.label(format!(
                "Drop tables last changed {} (version {}).",
                info.modified_date(),
                // By characters, not bytes: the hash comes from the server.
                info.hash.chars().take(8).collect::<String>()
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
