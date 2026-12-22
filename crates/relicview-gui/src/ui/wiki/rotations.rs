//! The Wiki's "Mission rotations" tab: how each mission type hands out its rotation
//! rewards (A, B, C).

use std::collections::BTreeSet;

use eframe::egui::{self, RichText};
use relicview_core::rotations::{self, ModeRules, Rotations};

#[derive(Default)]
pub struct RotationsPage {
    filter: String,
}

impl RotationsPage {
    /// `preferred` = the user's preferred mission types, marked on their sections.
    pub fn show(&mut self, ui: &mut egui::Ui, preferred: &BTreeSet<String>) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Mission rotations");
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    "What you need to do in each mission type to get a reward from rotation \
                     A, B or C. Rules come from the",
                );
                ui.hyperlink_to("Warframe wiki", rotations::rewards_page());
                ui.label("and may change with game updates.");
            });
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Filter mission types")
                    .desired_width(220.0),
            );
            ui.add_space(6.0);

            let filter = self.filter.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    let mut any = false;
                    for rules in rotations::MODES
                        .iter()
                        .filter(|m| m.mode.to_lowercase().contains(&filter))
                    {
                        any = true;
                        mode_section(ui, rules, preferred.contains(rules.mode));
                        ui.add_space(6.0);
                    }
                    if !any {
                        ui.weak("No mission type matches the filter.");
                    }
                });
        });
    }
}

fn mode_section(ui: &mut egui::Ui, rules: &ModeRules, preferred: bool) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(rules.mode).size(17.0).strong());
            if preferred {
                ui.weak("· preferred");
            }
        });
        ui.label(rules.summary);
        ui.add_space(2.0);
        egui::Grid::new(("rotations", rules.mode))
            .num_columns(2)
            .spacing([16.0, 3.0])
            .show(ui, |ui| match rules.rotations {
                Rotations::EndOfMission => {
                    ui.strong("Reward");
                    ui.label("Complete the mission");
                    ui.end_row();
                }
                Rotations::Undocumented => {
                    ui.strong("Rotations");
                    ui.weak("Not documented on the wiki");
                    ui.end_row();
                }
                Rotations::Aabc { .. } | Rotations::Fixed { .. } => {
                    for r in ["A", "B", "C"] {
                        ui.strong(format!("Rotation {r}"));
                        ui.label(capitalize(&rules.condition(Some(r)).unwrap_or_default()));
                        ui.end_row();
                    }
                }
            });
        let mut notes: Vec<&str> = Vec::new();
        if rules.is_aabc() {
            notes.push("Rewards repeat A, A, B, C.");
        }
        notes.extend(rules.notes);
        for n in notes {
            ui.horizontal_wrapped(|ui| {
                ui.weak("•");
                ui.weak(n);
            });
        }
        ui.horizontal(|ui| {
            ui.weak("Source:");
            ui.hyperlink_to(
                RichText::new(rules.source.trim_start_matches("https://")).small(),
                rules.source,
            );
        });
    });
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}
