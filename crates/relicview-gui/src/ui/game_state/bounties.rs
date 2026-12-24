//! Bounties: each open-world syndicate's bounty board, and the faction syndicates'
//! missions for today. A search box finds the bounties that can reward something: they
//! are highlighted and opened, with the matching rewards marked.

use eframe::egui::{self, Color32, RichText};
use jiff::Timestamp;
use relicview_core::worldstate::{Bounty, WorldState};

use super::{none_now, section, section_with, when};
use crate::ui::format;
use crate::ui::sections;

/// The search, kept while the app runs.
#[derive(Default)]
pub(super) struct BountiesTab {
    search: String,
}

impl BountiesTab {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, state: &WorldState, now: Timestamp) {
        let boards: Vec<_> = state
            .bounty_boards
            .iter()
            .filter(|b| b.expiry > now)
            .collect();

        let search = Search::new(&self.search);
        ui.horizontal(|ui| {
            ui.label("Find a reward:");
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("e.g. Riven, Arcane, Cryotic")
                    .desired_width(260.0),
            );
            if !self.search.is_empty() && ui.small_button("Clear").clicked() {
                self.search.clear();
            }
            if search.is_active() {
                let found = boards
                    .iter()
                    .flat_map(|b| &b.bounties)
                    .filter(|b| search.matches_bounty(b))
                    .count();
                match found {
                    0 => ui.weak("No bounty rewards that right now."),
                    1 => ui.weak("1 bounty rewards it."),
                    n => ui.weak(format!("{n} bounties reward it.")),
                };
            }
        });
        ui.add_space(8.0);

        if boards.is_empty() {
            section(ui, "Bounties", |ui| {
                none_now(
                    ui,
                    "The bounty boards are changing over. They're back in a minute.",
                );
            });
        }
        for board in boards {
            let mut note = String::new();
            if let Some(place) = &board.place {
                note.push_str(place);
                note.push_str(" · ");
            }
            note.push_str(&format!("New bounties {}", when(board.expiry, now)));
            section_with(ui, &board.syndicate, Some(note), |ui| {
                for (i, bounty) in board.bounties.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(4.0);
                    }
                    show_bounty(ui, bounty, (board.syndicate.as_str(), i), &search);
                }
            });
        }

        let nodes: Vec<_> = state
            .syndicate_nodes
            .iter()
            .filter(|s| s.expiry > now)
            .collect();
        if !nodes.is_empty() {
            section(ui, "Syndicate missions", |ui| {
                ui.weak("Missions that give extra standing with each faction syndicate today.");
                ui.add_space(4.0);
                egui::Grid::new("syndicate_nodes")
                    .num_columns(2)
                    .spacing([20.0, 6.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for syndicate in nodes {
                            ui.strong(&syndicate.syndicate);
                            ui.label(syndicate.nodes.join(", "));
                            ui.end_row();
                        }
                    });
            });
        }
    }
}

/// The search term, ready for matching: trimmed and lowercase. Empty means no search.
struct Search {
    term: String,
}

impl Search {
    fn new(text: &str) -> Self {
        Self {
            term: text.trim().to_lowercase(),
        }
    }

    fn is_active(&self) -> bool {
        !self.term.is_empty()
    }

    fn matches_reward(&self, reward: &str) -> bool {
        self.is_active() && reward.to_lowercase().contains(&self.term)
    }

    fn matches_bounty(&self, bounty: &Bounty) -> bool {
        bounty.rewards.iter().any(|r| self.matches_reward(r))
    }
}

/// The color matches are drawn in: green, lighter on the dark theme.
fn match_color(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(0x6F, 0xD0, 0x8C)
    } else {
        Color32::from_rgb(0x1E, 0x7B, 0x3C)
    }
}

fn show_bounty(ui: &mut egui::Ui, bounty: &Bounty, id: (&str, usize), search: &Search) {
    let mut facts = Vec::new();
    if let Some(levels) = &bounty.levels {
        facts.push(format!("level {levels}"));
    }
    if let Some(standing) = bounty.standing {
        facts.push(format!("{} standing", format::count(standing)));
    }
    if let Some(mastery) = bounty.min_mastery {
        facts.push(format!("Mastery Rank {mastery}+"));
    }
    let title = bounty.name.clone().unwrap_or_else(|| "Bounty".to_owned());
    let header = if facts.is_empty() {
        title
    } else {
        format!("{title} · {}", facts.join(" · "))
    };
    let is_match = search.matches_bounty(bounty);
    let highlight = match_color(ui);
    let header = if is_match {
        RichText::new(format!("★ {header}"))
            .color(highlight)
            .strong()
    } else {
        RichText::new(header)
    };
    let rewards = |ui: &mut egui::Ui| {
        if bounty.rewards.is_empty() {
            ui.weak("The game state doesn't list its rewards.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label("Possible rewards: ");
            for (i, reward) in bounty.rewards.iter().enumerate() {
                if i > 0 {
                    ui.label(", ");
                }
                if search.matches_reward(reward) {
                    ui.label(RichText::new(reward).color(highlight).strong());
                } else {
                    ui.label(reward);
                }
            }
        });
    };
    if search.is_active() {
        // While searching, matches are open and the rest closed. That isn't remembered:
        // the search term is part of the id, and clearing the search brings back how the
        // user left each bounty.
        egui::CollapsingHeader::new(header)
            .id_salt((id, &search.term))
            .default_open(is_match)
            .show(ui, rewards);
    } else {
        // Remembered by the bounty's place on its board (the boards change every few
        // hours, but each place keeps its level range).
        sections::expandable(ui, header, ("bounty", id.0, id.1))
            .starts(sections::Start::Closed)
            .show(ui, rewards);
    }
}
