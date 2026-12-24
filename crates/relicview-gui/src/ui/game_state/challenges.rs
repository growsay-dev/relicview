//! Challenges: Nightwave, the Circuit, Deep and Temporal Archimedea, Descendia, the 1999
//! Calendar and Conclave, each in a section that opens and closes.

use eframe::egui::{self, RichText};
use jiff::Timestamp;
use relicview_core::worldstate::{Archimedea, Modifier, WorldState};

use super::{collapsible, collapsible_with, ends, when};

/// The width of a challenge's "title / description" cell.
const CHALLENGE_WIDTH: f32 = 420.0;

pub(super) fn show(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    if let Some(nightwave) = &state.nightwave {
        let note = nightwave
            .expiry
            .map(|e| format!("{} · ends {}", nightwave.season, when(e, now)))
            .or_else(|| Some(nightwave.season.clone()));
        collapsible_with(ui, "nightwave", "Nightwave", note, |ui| {
            let open: Vec<_> = nightwave
                .challenges
                .iter()
                .filter(|c| c.expiry.is_none_or(|e| e > now))
                .collect();
            egui::Grid::new("nightwave")
                .num_columns(3)
                .spacing([20.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    for challenge in open {
                        ui.weak(challenge.kind.label());
                        ui.vertical(|ui| {
                            ui.set_min_width(CHALLENGE_WIDTH);
                            ui.strong(&challenge.title);
                            ui.label(&challenge.description);
                        });
                        ui.label(
                            challenge
                                .standing
                                .map(|s| format!("{} standing", crate::ui::format::count(s)))
                                .unwrap_or_default(),
                        );
                        ui.end_row();
                    }
                });
        });
    }

    if let Some(circuit) = &state.circuit {
        collapsible(ui, "The Circuit (Duviri)", |ui| {
            ui.weak("This week's choices. Changes at the weekly reset.");
            egui::Grid::new("circuit")
                .num_columns(2)
                .spacing([20.0, 6.0])
                .show(ui, |ui| {
                    if !circuit.warframes.is_empty() {
                        ui.strong("Normal: Warframes");
                        ui.label(circuit.warframes.join(", "));
                        ui.end_row();
                    }
                    if !circuit.weapons.is_empty() {
                        ui.strong("Steel Path: Incarnon weapons");
                        ui.label(circuit.weapons.join(", "));
                        ui.end_row();
                    }
                });
        });
    }

    for archimedea in &state.archimedeas {
        show_archimedea(ui, archimedea, now);
    }

    if let Some(descendia) = &state.descendia {
        let note = descendia.expiry.map(|e| ends(Some(e), now));
        collapsible_with(ui, "descendia", "Descendia", note, |ui| {
            egui::Grid::new("descendia")
                .num_columns(2)
                .spacing([16.0, 2.0])
                .striped(true)
                .show(ui, |ui| {
                    for (floor, line) in descendia.floors.iter().enumerate() {
                        ui.weak(format!("Floor {}", floor + 1));
                        ui.label(line);
                        ui.end_row();
                    }
                });
        });
    }

    if let Some(calendar) = &state.calendar {
        let title = match &calendar.season {
            Some(season) => format!("1999 Calendar ({season})"),
            None => "1999 Calendar".to_owned(),
        };
        let note = calendar.expiry.map(|e| ends(Some(e), now));
        collapsible_with(ui, "calendar_1999", &title, note, |ui| {
            for day in &calendar.days {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized(
                        [56.0, 16.0],
                        egui::Label::new(RichText::new(&day.date).weak()),
                    );
                    ui.vertical(|ui| {
                        for entry in &day.entries {
                            ui.label(entry);
                        }
                    });
                });
            }
            if let Some(kinepage) = &state.extras.kinepage {
                ui.add_space(4.0);
                ui.weak(format!("Kinepage: {kinepage}"));
            }
        });
    }

    let conclave: Vec<_> = state
        .conclave
        .iter()
        .filter(|c| c.expiry.is_none_or(|e| e > now))
        .collect();
    if !conclave.is_empty() {
        collapsible(ui, "Conclave", |ui| {
            egui::Grid::new("conclave")
                .num_columns(3)
                .spacing([20.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    for challenge in conclave {
                        ui.weak(if challenge.daily { "Daily" } else { "Weekly" });
                        ui.vertical(|ui| {
                            ui.set_min_width(CHALLENGE_WIDTH);
                            ui.strong(&challenge.title);
                            ui.label(&challenge.description);
                        });
                        ui.label(
                            challenge
                                .standing
                                .map(|s| format!("{s} standing"))
                                .unwrap_or_default(),
                        );
                        ui.end_row();
                    }
                });
        });
    }
}

fn show_archimedea(ui: &mut egui::Ui, archimedea: &Archimedea, now: Timestamp) {
    let note = archimedea.expiry.map(|e| ends(Some(e), now));
    collapsible_with(ui, &archimedea.name, &archimedea.name, note, |ui| {
        for (i, mission) in archimedea.missions.iter().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
            }
            let title = match &mission.faction {
                Some(faction) => format!("{}. {} ({faction})", i + 1, mission.mission_type),
                None => format!("{}. {}", i + 1, mission.mission_type),
            };
            ui.strong(title);
            if let Some(deviation) = &mission.deviation {
                modifier_line(ui, "Deviation", deviation);
            }
            for risk in &mission.risks {
                modifier_line(ui, if risk.hard { "Risk (hard)" } else { "Risk" }, risk);
            }
        }
        if !archimedea.personal_modifiers.is_empty() {
            ui.add_space(6.0);
            ui.strong("For the whole run");
            for modifier in &archimedea.personal_modifiers {
                modifier_line(ui, "Personal", modifier);
            }
        }
    });
}

/// "Deviation: Sporogenesis", with the description on hover.
fn modifier_line(ui: &mut egui::Ui, kind: &str, modifier: &Modifier) {
    let label = ui.label(format!("    {kind}: {}", modifier.name));
    if let Some(description) = &modifier.description {
        label.on_hover_text(description);
    }
}
