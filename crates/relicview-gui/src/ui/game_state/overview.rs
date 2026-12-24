//! Overview: what resets when, the clan's bonus planet and Simaris's target, the
//! day/night cycles, events, boosters, Acolytes, the Fomorian and Razorback build-up,
//! and the in-game news.

use eframe::egui::{self, RichText};
use jiff::Timestamp;
use relicview_core::worldstate::{GameEvent, WorldState};

use super::{ends, none_now, section, when};
use crate::ui::format;

pub(super) fn show(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    resets(ui, state, now);
    also_this_week(ui, state);
    cycles(ui, state, now);
    events(ui, state, now);
    if !state.boosters.is_empty() {
        boosters(ui, state, now);
    }
    if !state.acolytes.is_empty() {
        acolytes(ui, state);
    }
    if let Some(construction) = state.construction {
        section(ui, "Fomorian and Razorback", |ui| {
            ui.weak("When one reaches 100%, its attack opens on the star chart.");
            for (name, progress) in [
                ("Grineer Fomorian", construction.fomorian),
                ("Corpus Razorback Armada", construction.razorback),
            ] {
                if let Some(progress) = progress {
                    ui.horizontal(|ui| {
                        ui.add_sized([180.0, 18.0], egui::Label::new(name));
                        ui.add(
                            egui::ProgressBar::new((progress / 100.0) as f32)
                                .desired_width(240.0)
                                .text(format!("{progress:.1}%")),
                        );
                    });
                }
            }
        });
    }
    if !state.news.is_empty() {
        news(ui, state);
    }
}

fn resets(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    section(ui, "Resets", |ui| {
        for (i, reset) in state.resets(now).into_iter().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.strong(reset.name);
                ui.label(when(reset.at, now));
            });
            ui.weak(&reset.detail);
        }
        ui.add_space(4.0);
        ui.weak("The Sortie's and Archon Hunt's missions are on the Missions tab.");
    });
}

/// The clan's bonus planet and Simaris's target, which change with the weekly reset.
fn also_this_week(ui: &mut egui::Ui, state: &WorldState) {
    let extras = &state.extras;
    if extras.clan_bonus_planet.is_none() && extras.simaris_target.is_none() {
        return;
    }
    section(ui, "Also this week", |ui| {
        if let Some(planet) = &extras.clan_bonus_planet {
            ui.label(format!("Clan weekly initiative bonus planet: {planet}"));
        }
        if let Some(target) = &extras.simaris_target {
            ui.label(format!("Cephalon Simaris's Synthesis target: {target}"));
        }
    });
}

fn cycles(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    section(ui, "Day and night", |ui| {
        if state.cycles.is_empty() {
            none_now(ui, "The game state has no cycle times right now.");
            return;
        }
        egui::Grid::new("cycles")
            .num_columns(3)
            .min_col_width(130.0)
            .spacing([24.0, 8.0])
            .striped(true)
            .show(ui, |ui| {
                for cycle in &state.cycles {
                    let Some(current) = cycle.at(now) else {
                        continue;
                    };
                    ui.vertical(|ui| {
                        ui.strong(cycle.kind.place());
                        ui.weak(cycle.kind.subtitle());
                    });
                    ui.label(RichText::new(current.state).strong().size(16.0));
                    ui.label(format!(
                        "{} at {} · in {}",
                        current.next,
                        format::local_clock(current.ends),
                        format::countdown(now, current.ends)
                    ));
                    ui.end_row();
                }
            });
    });
}

fn events(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    section(ui, "Events", |ui| {
        let mut any = false;
        for event in state.active_events(now) {
            if any {
                ui.separator();
            }
            any = true;
            show_event(ui, event, now);
        }
        if !any {
            none_now(ui, "No events right now.");
        }
    });
}

fn show_event(ui: &mut egui::Ui, event: &GameEvent, now: Timestamp) {
    ui.strong(&event.name);
    if let Some(tooltip) = &event.tooltip {
        ui.label(tooltip);
    }
    if let Some(node) = &event.node {
        ui.weak(format!("Where: {node}"));
    }
    if let Some(progress) = event.progress {
        ui.add(
            egui::ProgressBar::new((progress / 100.0) as f32)
                .desired_width(240.0)
                .text(format!("{progress:.0}%")),
        );
    }
    if !event.rewards.is_empty() {
        ui.label(format!("Rewards: {}", event.rewards.join(", ")));
    }
    if event.expiry.is_some() {
        ui.weak(ends(event.expiry, now));
    }
}

fn boosters(ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
    section(ui, "Boosters", |ui| {
        for booster in &state.boosters {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&booster.description);
                ui.weak(ends(booster.expiry, now));
            });
        }
    });
}

fn acolytes(ui: &mut egui::Ui, state: &WorldState) {
    section(ui, "Acolytes", |ui| {
        for acolyte in &state.acolytes {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&acolyte.name);
                if let Some(health) = acolyte.health {
                    ui.label(format!("{health:.0}% health"));
                }
                match (&acolyte.last_seen, acolyte.discovered) {
                    (Some(place), true) => ui.label(format!("Found at {place}")),
                    (Some(place), false) => ui.weak(format!("Last seen at {place}")),
                    (None, _) => ui.weak("Not found yet"),
                };
            });
        }
    });
}

fn news(ui: &mut egui::Ui, state: &WorldState) {
    section(ui, "News", |ui| {
        for item in &state.news {
            ui.horizontal_wrapped(|ui| {
                if let Some(date) = item.date {
                    ui.weak(format::local_date(date));
                }
                match &item.link {
                    Some(link) => {
                        ui.hyperlink_to(&item.message, link);
                    }
                    None => {
                        ui.label(&item.message);
                    }
                }
            });
        }
    });
}
