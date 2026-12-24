//! Challenges: Nightwave, the Circuit, Deep and Temporal Archimedea, Descendia, the 1999
//! Calendar and Conclave, each in a section that opens and closes.

use eframe::egui::{self, Color32, RichText, WidgetText};
use jiff::Timestamp;
use relicview_core::worldstate::{Archimedea, ChallengeKind, Modifier, WorldState};

use super::shared_lib::cards::{collapsible, collapsible_with};
use super::shared_lib::times::{ends, when_text};
use crate::ui::shared_lib::theme::{self, ColorRole};

/// The badge color for a challenge's kind: daily ones good, weekly ones like links, elite
/// ones as a warning.
fn kind_color(ui: &egui::Ui, kind: ChallengeKind) -> Color32 {
    match kind {
        ChallengeKind::Daily => theme::color(ui, ColorRole::Good),
        ChallengeKind::Weekly => theme::color(ui, ColorRole::Link),
        ChallengeKind::EliteWeekly => theme::color(ui, ColorRole::Warning),
    }
}

/// "4,500 standing" in the good color, or nothing.
fn standing_label(ui: &mut egui::Ui, standing: Option<String>) {
    match standing {
        Some(standing) => ui.label(
            RichText::new(format!("{standing} standing"))
                .strong()
                .color(theme::color(ui, ColorRole::Good)),
        ),
        None => ui.label(""),
    };
}

/// The width of a challenge's "title / description" cell.
const CHALLENGE_WIDTH: f32 = 420.0;

pub(super) fn show(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    if let Some(nightwave) = &state.nightwave {
        let note: Option<WidgetText> = match nightwave.expiry {
            Some(e) => Some(when_text(ui, &format!("{} · ends ", nightwave.season), e, now).into()),
            None => Some(nightwave.season.clone().into()),
        };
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
                        theme::badge(ui, challenge.kind.label(), kind_color(ui, challenge.kind));
                        ui.vertical(|ui| {
                            ui.set_min_width(CHALLENGE_WIDTH);
                            ui.strong(&challenge.title);
                            ui.weak(&challenge.description);
                        });
                        standing_label(
                            ui,
                            challenge.standing.map(crate::ui::shared_lib::format::count),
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
                    let heading = theme::color(ui, ColorRole::Heading);
                    if !circuit.warframes.is_empty() {
                        ui.strong("Normal: Warframes");
                        ui.label(RichText::new(circuit.warframes.join(", ")).color(heading));
                        ui.end_row();
                    }
                    if !circuit.weapons.is_empty() {
                        ui.label(
                            RichText::new("Steel Path: Incarnon weapons")
                                .strong()
                                .color(theme::color(ui, ColorRole::Warning)),
                        );
                        ui.label(RichText::new(circuit.weapons.join(", ")).color(heading));
                        ui.end_row();
                    }
                });
        });
    }

    for archimedea in &state.archimedeas {
        show_archimedea(ui, archimedea, now);
    }

    if let Some(descendia) = &state.descendia {
        let note = descendia.expiry.map(|e| ends(ui, Some(e), now));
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
        let note = calendar.expiry.map(|e| ends(ui, Some(e), now));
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
                        let kind = if challenge.daily {
                            ChallengeKind::Daily
                        } else {
                            ChallengeKind::Weekly
                        };
                        theme::badge(ui, kind.label(), kind_color(ui, kind));
                        ui.vertical(|ui| {
                            ui.set_min_width(CHALLENGE_WIDTH);
                            ui.strong(&challenge.title);
                            ui.weak(&challenge.description);
                        });
                        standing_label(ui, challenge.standing.map(|s| s.to_string()));
                        ui.end_row();
                    }
                });
        });
    }
}

fn show_archimedea(ui: &mut egui::Ui, archimedea: &Archimedea, now: Timestamp) {
    let note = archimedea.expiry.map(|e| ends(ui, Some(e), now));
    collapsible_with(ui, &archimedea.name, &archimedea.name, note, |ui| {
        for (i, mission) in archimedea.missions.iter().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{}. {}", i + 1, mission.mission_type));
                if let Some(faction) = &mission.faction {
                    let color = theme::faction(ui, faction).unwrap_or(ui.visuals().text_color());
                    ui.label(RichText::new(faction).color(color));
                }
            });
            if let Some(deviation) = &mission.deviation {
                let color = theme::color(ui, ColorRole::Heading);
                modifier_line(ui, "Deviation", deviation, color);
            }
            for risk in &mission.risks {
                let (kind, role) = if risk.hard {
                    ("Risk (hard)", ColorRole::Bad)
                } else {
                    ("Risk", ColorRole::Warning)
                };
                modifier_line(ui, kind, risk, theme::color(ui, role));
            }
        }
        if !archimedea.personal_modifiers.is_empty() {
            ui.add_space(6.0);
            ui.strong("For the whole run");
            for modifier in &archimedea.personal_modifiers {
                let color = theme::color(ui, ColorRole::Link);
                modifier_line(ui, "Personal", modifier, color);
            }
        }
    });
}

/// "Deviation: Sporogenesis", the kind in `color`, with the description on hover.
fn modifier_line(ui: &mut egui::Ui, kind: &str, modifier: &Modifier, color: Color32) {
    let label = ui
        .horizontal(|ui| {
            ui.add_space(16.0);
            ui.label(RichText::new(format!("{kind}:")).color(color));
            ui.label(&modifier.name)
        })
        .inner;
    if let Some(description) = &modifier.description {
        label.on_hover_text(description);
    }
}
