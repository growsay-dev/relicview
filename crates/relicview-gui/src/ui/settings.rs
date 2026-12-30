//! Preferences (saved in the database) and drop-data controls.

use eframe::egui;
use relicview_core::update::InstallKind;
use relicview_core::{ColorChoices, HISTORY_SIZES, Preferences};

use std::collections::HashMap;

use super::DataState;
use super::links::{self, SUPPORT_LINKS};
use super::shared_lib::sections::{self, Start};
use super::shared_lib::theme::{self, ColorGroup, ColorRole};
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
    /// Hex boxes being typed in: what's typed so far. A color is saved only once it's
    /// valid, so this keeps half-typed text between frames.
    typing: HashMap<ColorRole, String>,
}

impl SettingsPage {
    /// Saved preferences arrived: show their colors, not what was being typed.
    pub fn on_preferences_loaded(&mut self) {
        self.typing.clear();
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

    /// Light or dark mode, and every color. Returns `true` when one changed.
    fn appearance_section(&mut self, ui: &mut egui::Ui, prefs: &mut Preferences) -> bool {
        let mut changed = false;
        ui.label(theme::card_title(ui, "Appearance"));
        ui.weak(
            "Every color RelicView uses. Each has a built-in color for dark and for light \
             mode; pick your own to replace it in both.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Mode");
            ui.add_space(8.0);
            ui.label("Dark");
            changed |= toggle_switch(ui, &mut prefs.light_mode)
                .on_hover_text("Switch between dark and light mode")
                .changed();
            ui.label("Light");
            ui.add_space(16.0);
            let any_custom = ColorRole::ALL
                .iter()
                .any(|role| role.choice(&prefs.colors).is_some());
            let reset_all = ui
                .add_enabled(any_custom, egui::Button::new("Reset all colors"))
                .on_hover_text("Go back to the built-in colors");
            if reset_all.clicked() {
                prefs.colors = ColorChoices::default();
                self.typing.clear();
                changed = true;
            }
        });
        ui.add_space(6.0);
        for group in ColorGroup::ALL {
            sections::expandable(ui, group.label(), ("settings_colors", group.label()))
                .starts(Start::Closed)
                .show(ui, |ui| {
                    egui::Grid::new(("colors", group.label()))
                        .num_columns(4)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            for role in group.roles() {
                                changed |= self.color_row(ui, role, &mut prefs.colors);
                                ui.end_row();
                            }
                        });
                });
        }
        changed
    }

    /// One color: its name, a swatch that opens a color picker, a hex box and Reset.
    /// Returns `true` when the saved color changed.
    fn color_row(&mut self, ui: &mut egui::Ui, role: ColorRole, colors: &mut ColorChoices) -> bool {
        let mut changed = false;
        ui.label(role.label()).on_hover_text(role.description());

        let current = theme::color(ui, role);
        let mut picked = current;
        let picker = egui::color_picker::color_edit_button_srgba(
            ui,
            &mut picked,
            egui::color_picker::Alpha::Opaque,
        );
        if picker.changed() && picked != current {
            *role.choice_mut(colors) = Some(theme::to_hex(picked));
            self.typing.remove(&role);
            changed = true;
        }

        let mut typed = self
            .typing
            .get(&role)
            .cloned()
            .unwrap_or_else(|| theme::to_hex(current));
        let edit = ui.add_sized(
            [84.0, ui.spacing().interact_size.y],
            egui::TextEdit::singleline(&mut typed)
                .char_limit(7)
                .font(egui::TextStyle::Monospace)
                .hint_text("#RRGGBB"),
        );
        let valid = theme::parse_hex(&typed);
        if edit.changed() {
            if let Some(c) = valid {
                *role.choice_mut(colors) = Some(theme::to_hex(c));
                changed = true;
            }
            self.typing.insert(role, typed);
        } else if !edit.has_focus() {
            self.typing.remove(&role);
        }

        ui.horizontal(|ui| {
            let custom = role.choice(colors).is_some();
            let reset = ui
                .add_enabled(custom, egui::Button::new("Reset").small())
                .on_hover_text("Use the built-in color");
            if reset.clicked() {
                *role.choice_mut(colors) = None;
                self.typing.remove(&role);
                changed = true;
            }
            if edit.has_focus() && valid.is_none() {
                theme::error_label(ui, "Use a hex color like #F2C254");
            }
        });
        changed
    }
}

/// Layout settings. Returns `true` when one changed.
/// Returns `PreferencesChanged`, `ResetSections` or `None`.
fn layout_section(ui: &mut egui::Ui, prefs: &mut Preferences) -> SettingsAction {
    let mut changed = false;
    let mut reset_sections = false;
    ui.label(theme::card_title(ui, "Layout"));
    ui.add_space(4.0);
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
    ui.label(theme::card_title(ui, "Updates"));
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
        ui.horizontal(|ui| {
            ui.label(theme::page_title_text(ui, "Settings"));
            header_buttons(ui, install_kind);
        });
        ui.weak("Saved on this computer as you change them.");
        ui.add_space(10.0);

        theme::card(ui, |ui| {
            ui.label(theme::card_title(ui, "Preferred mission types"));
            ui.weak(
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
        });

        theme::card(ui, |ui| {
            if page.appearance_section(ui, prefs) {
                action = SettingsAction::PreferencesChanged;
            }
        });

        theme::card(ui, |ui| {
            let layout = layout_section(ui, prefs);
            if layout != SettingsAction::None {
                action = layout;
            }
        });

        theme::card(ui, |ui| {
            ui.label(theme::card_title(ui, "Drop data"));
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

        theme::card(ui, |ui| {
            if let Some(a) = updates_section(ui, prefs, updates, install_kind) {
                action = a;
            }
        });
    });
    action
}

/// Buttons at the right end of the title's row: report a bug on RelicView's GitHub issues,
/// see the reported ones, and support RelicView ([`SUPPORT_LINKS`]).
fn header_buttons(ui: &mut egui::Ui, install_kind: &InstallKind) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // The page's scroll bar floats over its right edge: keep the buttons clear of it.
        ui.add_space(ui.spacing().scroll.bar_width + 4.0);
        // Right to left: the first button added is the rightmost.
        let accent = theme::color(ui, ColorRole::Accent);
        let text_color = theme::color(ui, ColorRole::Text);
        for link in SUPPORT_LINKS {
            let text = egui::RichText::new(link.name).color(text_color);
            if ui
                .add(egui::Button::new(text).fill(accent))
                .on_hover_text(format!(
                    "RelicView is free. If it helps you, you can support its development \
                     here.\n{}",
                    link.url
                ))
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(link.url));
            }
        }
        if ui
            .button("See reported bugs")
            .on_hover_text("Every open bug report and feature request")
            .clicked()
        {
            ui.ctx()
                .open_url(egui::OpenUrl::new_tab(links::issues_page()));
        }
        if ui
            .button("Report a bug")
            .on_hover_text(
                "Found something wrong, or missing? This opens a new GitHub report in your \
                 browser with your version and system already filled in (it needs a free \
                 GitHub account). Nothing is sent until you submit it there.",
            )
            .clicked()
        {
            let url = links::new_bug_report(install_kind);
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    });
}
