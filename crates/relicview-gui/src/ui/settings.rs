//! Preferences (saved in the database) and drop-data controls.

use eframe::egui::{self, RichText};
use relicview_core::update::InstallKind;
use relicview_core::{HISTORY_SIZES, Preferences};

use super::DataState;
use super::theme::{self, Highlight};
use super::update::Updates;

/// What the user did on this page this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    PreferencesChanged,
    Refresh {
        force: bool,
    },
    /// "Check for a new version" was clicked.
    CheckForUpdate,
    /// "Reset sections" was clicked: every section back to how it starts.
    ResetSections,
}

/// State the Settings page keeps between frames.
#[derive(Default)]
pub struct SettingsPage {
    resurgence_color_box: ColorBox,
    prime_legends_color_box: ColorBox,
}

/// What's typed in one color box. It's saved only once it's a valid color, so this keeps
/// the half-typed text between frames.
#[derive(Default)]
struct ColorBox {
    hex: String,
    /// `hex` has been filled in from the preferences.
    loaded: bool,
}

impl SettingsPage {
    /// Saved preferences arrived: show their colors, not the defaults'.
    pub fn on_preferences_loaded(&mut self) {
        self.resurgence_color_box.loaded = false;
        self.prime_legends_color_box.loaded = false;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        prefs: &mut Preferences,
        mission_types: &[String],
        data: &DataState,
        updates: &Updates,
        install_kind: &InstallKind,
    ) -> SettingsAction {
        show(ui, prefs, mission_types, data, updates, install_kind, self)
    }

    fn color_box(&mut self, highlight: Highlight) -> &mut ColorBox {
        match highlight {
            Highlight::Resurgence => &mut self.resurgence_color_box,
            Highlight::PrimeLegends => &mut self.prime_legends_color_box,
        }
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

                for highlight in Highlight::ALL {
                    ui.label(format!("{} color", highlight.label()));
                    // The automatic color depends on the theme, which may have just changed.
                    let dark_mode = !prefs.light_mode;
                    let (auto, custom_hex) = highlight.saved_choice(prefs);
                    let color_box = self.color_box(highlight);
                    changed |= color_row(ui, highlight, dark_mode, auto, custom_hex, color_box);
                    ui.end_row();
                }
            });
        ui.horizontal(|ui| {
            ui.weak("Preview:");
            ui.label(RichText::new("Sevagoth Prime").color(theme::resurgence(ui)));
            ui.label(RichText::new("Volt Prime").color(theme::prime_legends(ui)));
        });
        changed
    }
}

/// One color setting: an "Automatic" checkbox, a hex box (disabled while Automatic is
/// checked) and a swatch. Returns `true` when the saved choice changed.
fn color_row(
    ui: &mut egui::Ui,
    highlight: Highlight,
    dark_mode: bool,
    auto: &mut bool,
    custom_hex: &mut Option<String>,
    color_box: &mut ColorBox,
) -> bool {
    let mut changed = false;
    let auto_hex = theme::to_hex(highlight.auto_color(dark_mode));
    if !color_box.loaded {
        color_box.hex = custom_hex.clone().unwrap_or(auto_hex.clone());
        color_box.loaded = true;
    }
    ui.horizontal(|ui| {
        let auto_toggled = ui
            .checkbox(auto, "Automatic")
            .on_hover_text("Use the built-in color, adjusted for light or dark mode")
            .changed();
        if auto_toggled {
            if !*auto {
                // Start the custom color from the one currently shown.
                let start = custom_hex.clone().unwrap_or(auto_hex.clone());
                color_box.hex = start.clone();
                *custom_hex = Some(start);
            }
            changed = true;
        }

        let mut shown = if *auto {
            auto_hex.clone()
        } else {
            color_box.hex.clone()
        };
        let edit = ui.add_enabled(
            !*auto,
            egui::TextEdit::singleline(&mut shown)
                .char_limit(7)
                .desired_width(72.0)
                .font(egui::TextStyle::Monospace)
                .hint_text("#RRGGBB"),
        );
        let valid = theme::parse_hex(&shown);
        if !*auto && edit.changed() {
            color_box.hex = shown;
            if let Some(c) = valid {
                *custom_hex = Some(theme::to_hex(c));
                changed = true;
            }
        }

        // Swatch: the color that is (or would be) used.
        let preview = valid.unwrap_or_else(|| theme::color(ui, highlight));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 3.0, preview);
        ui.painter().rect_stroke(
            rect,
            3.0,
            ui.visuals().widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        if !*auto && valid.is_none() {
            ui.colored_label(ui.visuals().error_fg_color, "Use a hex color like #F2C254");
        }
    });
    changed
}

/// Layout settings. Returns `true` when one changed.
/// Returns `PreferencesChanged`, `ResetSections` or `None`.
fn layout_section(ui: &mut egui::Ui, prefs: &mut Preferences) -> SettingsAction {
    let mut changed = false;
    let mut reset_sections = false;
    ui.strong("Layout");
    egui::Grid::new("layout")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label("Expandable sections start");
            ui.horizontal(|ui| {
                ui.label("Closed");
                changed |= toggle_switch(ui, &mut prefs.sections_start_open)
                    .on_hover_text(
                        "Whether sections like a part's relic list and a relic's \
                         \"Where to farm\" start opened or closed",
                    )
                    .changed();
                ui.label("Open");
                ui.add_space(12.0);
                reset_sections = ui
                    .button("Reset sections")
                    .on_hover_text(
                        "Sections remember whether you left them open or closed. This \
                         forgets that, so every section starts the way this setting says \
                         again (bounty reward lists and Teshin's lists start closed)",
                    )
                    .clicked();
            });
            ui.end_row();

            ui.label("Back and Forward remember");
            ui.horizontal(|ui| {
                let size = egui::DragValue::new(&mut prefs.history_size)
                    .range(HISTORY_SIZES)
                    .speed(1.0);
                changed |= ui
                    .add(size)
                    .on_hover_text(
                        "How many places the Back button can return to. Drag or type a \
                         number; lowering it forgets the oldest places.",
                    )
                    .changed();
                ui.label("places");
            });
            ui.end_row();
        });
    if reset_sections {
        SettingsAction::ResetSections
    } else if changed {
        SettingsAction::PreferencesChanged
    } else {
        SettingsAction::None
    }
}

/// The app's version and update settings.
fn updates_section(
    ui: &mut egui::Ui,
    prefs: &mut Preferences,
    updates: &Updates,
    install_kind: &InstallKind,
) -> Option<SettingsAction> {
    let mut action = None;
    ui.add_space(16.0);
    ui.separator();
    ui.strong("Updates");
    ui.label(install_kind.version_line());
    if let Some(note) = install_kind.manual_update_note() {
        ui.weak(note);
    }
    egui::Grid::new("updates")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label("Check for updates at startup");
            ui.horizontal(|ui| {
                ui.label("Off");
                let toggled = toggle_switch(ui, &mut prefs.check_for_updates_at_startup)
                    .on_hover_text(
                        "When on, RelicView looks for a new version every time it starts. \
                         Updates are a clean reinstall that keeps your settings. Copies \
                         that can't update themselves show a link instead.",
                    )
                    .changed();
                if toggled {
                    action = Some(SettingsAction::PreferencesChanged);
                }
                ui.label("On");
            });
            ui.end_row();

            // Only matters when the startup check runs.
            let checking = prefs.check_for_updates_at_startup;
            ui.add_enabled(checking, egui::Label::new("Ask before installing"));
            ui.add_enabled_ui(checking, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Off");
                    let toggled = toggle_switch(ui, &mut prefs.ask_before_updating)
                        .on_hover_text(
                            "When on, a new version found at startup is only installed \
                             if you choose \"Update and restart\". When off, it's installed \
                             right away and RelicView restarts.",
                        )
                        .changed();
                    if toggled {
                        action = Some(SettingsAction::PreferencesChanged);
                    }
                    ui.label("On");
                });
            });
            ui.end_row();
        });
    ui.horizontal(|ui| {
        let check = ui
            .add_enabled(
                !updates.busy(),
                egui::Button::new("Check for a new version"),
            )
            .on_hover_text("Asks before installing anything");
        if check.clicked() {
            action = Some(SettingsAction::CheckForUpdate);
        }
        if updates.busy() {
            ui.spinner();
        }
        if let Some(status) = updates.status_text() {
            ui.label(status);
        }
    });
    action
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
    updates: &Updates,
    install_kind: &InstallKind,
    page: &mut SettingsPage,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Settings");
        ui.add_space(8.0);

        ui.strong("Preferred mission types");
        ui.label(
            "Pick the mission types you like to run. Each Prime part then shows a \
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
        let layout = layout_section(ui, prefs);
        if layout != SettingsAction::None {
            action = layout;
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

        if let Some(a) = updates_section(ui, prefs, updates, install_kind) {
            action = a;
        }
    });
    action
}
