//! Missions: today's Sortie, this week's Archon Hunt, alerts, invasions, Kuva Siphons and
//! Arbitration.

use eframe::egui::{self, RichText};
use jiff::Timestamp;
use relicview_core::worldstate::{Invasion, SpecialMission, StagedMissions, WorldState};

use super::{PLACE_WIDTH, none_now, section, section_with, when};
use crate::ui::format;

pub(super) fn show(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    staged(ui, "Sortie", state.sortie.as_ref(), now);
    staged(ui, "Archon Hunt", state.archon_hunt.as_ref(), now);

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
                ui.label(mission_line(
                    &alert.mission_type,
                    &alert.node,
                    alert.faction.as_deref(),
                    alert.levels.as_deref(),
                ));
                if let Some(reward) = &alert.reward {
                    ui.label(format!("Reward: {reward}"));
                }
                ui.weak(format!("Ends in {}", format::countdown(now, alert.expiry)));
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

/// "Defense · Stephano (Uranus) · Grineer · level 15-20"
fn mission_line(
    mission_type: &str,
    node: &str,
    faction: Option<&str>,
    levels: Option<&str>,
) -> String {
    let mut parts = vec![mission_type.to_owned(), node.to_owned()];
    parts.extend(faction.map(str::to_owned));
    parts.extend(levels.map(|l| format!("level {l}")));
    parts.join(" · ")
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
    let note = Some(format!("Ends {}", when(missions.expiry, now)));
    section_with(ui, title, note, |ui| {
        let boss = match &missions.faction {
            Some(faction) if !missions.boss.is_empty() => {
                format!("{} ({faction})", missions.boss)
            }
            Some(faction) => faction.clone(),
            None => missions.boss.clone(),
        };
        if !boss.is_empty() {
            ui.strong(boss);
        }
        egui::Grid::new(("stages", title))
            .num_columns(3)
            .spacing([20.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                for (stage, mission) in missions.missions.iter().enumerate() {
                    ui.label(RichText::new(format!("{}", stage + 1)).weak());
                    ui.vertical(|ui| {
                        ui.set_min_width(PLACE_WIDTH);
                        ui.strong(&mission.mission_type);
                        ui.label(&mission.node);
                    });
                    match &mission.modifier {
                        Some(modifier) => {
                            let label = ui.label(modifier);
                            if let Some(description) = &mission.modifier_description {
                                label.on_hover_text(description);
                            }
                        }
                        None => {
                            ui.label("");
                        }
                    }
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
                ui.label(&side.faction);
                match &side.reward {
                    Some(reward) => ui.label(reward),
                    None => ui.weak("No reward"),
                };
                ui.end_row();
            }
        });
    if let Some(progress) = invasion.attacker_progress {
        ui.add(
            egui::ProgressBar::new((progress / 100.0) as f32)
                .desired_width(280.0)
                .text(format!(
                    "{} {progress:.0}% · {} {:.0}%",
                    invasion.attacker.faction,
                    invasion.defender.faction,
                    100.0 - progress
                )),
        );
    }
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
                ui.label(mission.enemy.as_deref().unwrap_or(""));
                ui.label(format!(
                    "Ends in {}",
                    format::countdown(now, mission.expiry)
                ));
                ui.end_row();
            }
        });
}
