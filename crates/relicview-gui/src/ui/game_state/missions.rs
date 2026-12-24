//! Missions: today's Sortie, this week's Archon Hunt, alerts, invasions, Kuva Siphons and
//! Arbitration.

use eframe::egui::{self, RichText};
use jiff::Timestamp;
use relicview_core::worldstate::{Invasion, SpecialMission, StagedMissions, WorldState};

use super::shared_lib::cards::{PLACE_WIDTH, none_now, section, section_with, two_columns};
use super::shared_lib::times::when_text;
use crate::ui::shared_lib::format;
use crate::ui::shared_lib::theme::{self, ColorRole};

pub(super) fn show(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    two_columns(
        ui,
        |ui| staged(ui, "Sortie", state.sortie.as_ref(), now),
        |ui| staged(ui, "Archon Hunt", state.archon_hunt.as_ref(), now),
    );

    let alerts: Vec<_> = state.alerts.iter().filter(|a| a.expiry > now).collect();
    if !alerts.is_empty() {
        section(ui, "Alerts", |ui| {
            for (i, alert) in alerts.into_iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                if let Some(name) = &alert.name {
                    ui.strong(name);
                }
                mission_line(
                    ui,
                    &alert.mission_type,
                    &alert.node,
                    alert.faction.as_deref(),
                    alert.levels.as_deref(),
                );
                if let Some(reward) = &alert.reward {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Reward:");
                        ui.label(
                            RichText::new(reward)
                                .strong()
                                .color(theme::color(ui, ColorRole::Good)),
                        );
                    });
                }
                countdown_label(ui, now, alert.expiry);
            }
        });
    }

    section(ui, "Invasions", |ui| {
        if state.invasions.is_empty() {
            none_now(ui, "No invasions right now.");
            return;
        }
        ui.weak("Fight for either side to earn its reward.");
        ui.add_space(4.0);
        for (i, invasion) in state.invasions.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            show_invasion(ui, invasion);
        }
    });

    let kuva: Vec<_> = state.kuva.iter().filter(|k| k.expiry > now).collect();
    if !kuva.is_empty() {
        section(ui, "Kuva Siphons and Floods", |ui| {
            special_grid(ui, "kuva", &kuva, now);
        });
    }
    if let Some(arbitration) = state.arbitration.as_ref().filter(|a| a.expiry > now) {
        section(ui, "Arbitration", |ui| {
            special_grid(ui, "arbitration", &[arbitration], now);
        });
    }
}

/// "Defense · Stephano (Uranus) · Grineer · level 15-20", the faction in its color.
fn mission_line(
    ui: &mut egui::Ui,
    mission_type: &str,
    node: &str,
    faction: Option<&str>,
    levels: Option<&str>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.strong(mission_type);
        ui.weak("·");
        ui.label(node);
        if let Some(faction) = faction {
            ui.weak("·");
            faction_label(ui, faction);
        }
        if let Some(levels) = levels {
            ui.weak(format!("· level {levels}"));
        }
    });
}

/// A faction's name in its color, or plain if it has none.
fn faction_label(ui: &mut egui::Ui, faction: &str) {
    match theme::faction(ui, faction) {
        Some(color) => ui.label(RichText::new(faction).color(color)),
        None => ui.label(faction),
    };
}

/// "Ends in 3h 20m", in the countdown color.
fn countdown_label(ui: &mut egui::Ui, now: Timestamp, at: Timestamp) {
    ui.label(
        RichText::new(format!("Ends in {}", format::countdown(now, at)))
            .color(theme::countdown(ui, now, at)),
    );
}

fn staged(ui: &mut egui::Ui, title: &str, missions: Option<&StagedMissions>, now: Timestamp) {
    let Some(missions) = missions.filter(|m| m.expiry > now) else {
        section(ui, title, |ui| {
            none_now(
                ui,
                "Not in the game state yet. Its reset time is on the Overview tab.",
            );
        });
        return;
    };
    let note = Some(when_text(ui, "Ends ", missions.expiry, now));
    section_with(ui, title, note, |ui| {
        ui.horizontal_wrapped(|ui| {
            if !missions.boss.is_empty() {
                ui.label(
                    RichText::new(&missions.boss)
                        .strong()
                        .size(16.0)
                        .color(theme::color(ui, ColorRole::Bad)),
                );
            }
            if let Some(faction) = &missions.faction {
                faction_label(ui, faction);
            }
        });
        egui::Grid::new(("stages", title))
            .num_columns(2)
            .spacing([12.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                for (stage, mission) in missions.missions.iter().enumerate() {
                    ui.label(
                        RichText::new(format!("{}", stage + 1))
                            .size(16.0)
                            .color(theme::color(ui, ColorRole::Heading)),
                    );
                    ui.vertical(|ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(&mission.mission_type);
                            ui.weak(&mission.node);
                        });
                        if let Some(modifier) = &mission.modifier {
                            let label = ui.label(
                                RichText::new(modifier).color(theme::color(ui, ColorRole::Warning)),
                            );
                            if let Some(description) = &mission.modifier_description {
                                label.on_hover_text(description);
                            }
                        }
                    });
                    ui.end_row();
                }
            });
    });
}

fn show_invasion(ui: &mut egui::Ui, invasion: &Invasion) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(&invasion.node);
        ui.weak(&invasion.description);
    });
    egui::Grid::new(("invasion", &invasion.node))
        .num_columns(2)
        .spacing([20.0, 2.0])
        .show(ui, |ui| {
            for side in [&invasion.attacker, &invasion.defender] {
                faction_label(ui, &side.faction);
                match &side.reward {
                    Some(reward) => {
                        ui.label(RichText::new(reward).color(theme::color(ui, ColorRole::Good)))
                    }
                    None => ui.weak("No reward"),
                };
                ui.end_row();
            }
        });
    if let Some(progress) = invasion.attacker_progress {
        tug_of_war(ui, invasion, (progress / 100.0) as f32);
    }
}

/// The invasion's progress: the attacker's share from the left in its faction's color,
/// the defender's from the right in its own.
fn tug_of_war(ui: &mut egui::Ui, invasion: &Invasion, attacker_share: f32) {
    let fallback = theme::color(ui, ColorRole::Accent);
    let attacker = theme::faction(ui, &invasion.attacker.faction).unwrap_or(fallback);
    let defender = theme::faction(ui, &invasion.defender.faction).unwrap_or(fallback);
    let size = egui::vec2(ui.available_width().min(320.0), 18.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = rect.height() / 2.0;
    let share = attacker_share.clamp(0.0, 1.0);
    let split = rect.left() + rect.width() * share;
    painter.rect_filled(rect, radius, defender.gamma_multiply(0.75));
    let attacker_rect = egui::Rect::from_min_max(rect.min, egui::pos2(split, rect.max.y));
    painter.rect_filled(attacker_rect, radius, attacker.gamma_multiply(0.75));
    let text = format!(
        "{} {:.0}% · {} {:.0}%",
        invasion.attacker.faction,
        share * 100.0,
        invasion.defender.faction,
        (1.0 - share) * 100.0
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(12.0),
        egui::Color32::WHITE,
    );
}

fn special_grid(ui: &mut egui::Ui, id: &str, missions: &[&SpecialMission], now: Timestamp) {
    egui::Grid::new(id)
        .num_columns(3)
        .spacing([20.0, 6.0])
        .striped(true)
        .show(ui, |ui| {
            for mission in missions {
                ui.vertical(|ui| {
                    ui.set_min_width(PLACE_WIDTH);
                    ui.strong(&mission.mission_type);
                    ui.label(&mission.node);
                });
                faction_label(ui, mission.enemy.as_deref().unwrap_or(""));
                countdown_label(ui, now, mission.expiry);
                ui.end_row();
            }
        });
}
