//! Bounties: each open-world syndicate's bounty board, the faction syndicates' missions
//! for today, and what the bounties the game picks itself can reward (the Holdfasts,
//! Cavia, the Hex and Fornax; see `relicview_core::reward_boards`).
//!
//! A search box finds the bounties that can reward something: they are highlighted and
//! opened, with the matching rewards marked.

use eframe::egui::{self, Color32, RichText, WidgetText};
use jiff::Timestamp;
use relicview_core::reward_boards::{BoardKind, RewardBoard, RewardTier};
use relicview_core::worldstate::{Bounty, WorldState};

use super::shared_lib::cards::{none_now, section, section_with};
use super::shared_lib::times::when_text;
use crate::ui::shared_lib::format;
use crate::ui::shared_lib::sections;
use crate::ui::shared_lib::theme::{self, ColorRole};

/// The search, kept while the app runs.
#[derive(Default)]
pub(super) struct BountiesTab {
    search: String,
}

impl BountiesTab {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &WorldState,
        reward_boards: &[RewardBoard],
        now: Timestamp,
    ) {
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
                    .hint_text("e.g. Riven, Arcane, Axi A25")
                    .desired_width(260.0),
            );
            if !self.search.is_empty() && ui.small_button("Clear").clicked() {
                self.search.clear();
            }
            if search.is_active() {
                let up_now = boards
                    .iter()
                    .flat_map(|b| &b.bounties)
                    .filter(|b| search.matches_any(b.rewards.iter().map(String::as_str)))
                    .count();
                let possible = reward_boards
                    .iter()
                    .flat_map(|b| &b.tiers)
                    .filter(|t| search.matches_any(t.items()))
                    .count();
                ui.weak(match (up_now, possible) {
                    (0, 0) => "Nothing on these boards rewards that.".to_owned(),
                    (up_now, possible) => {
                        format!("Up now: {up_now} · Picked by the game: {possible}")
                    }
                })
                .on_hover_text(
                    "\"Up now\" counts the bounties on the boards right now. \"Picked by \
                     the game\" counts the bounty levels and missions further down that \
                     can reward it: the game picks those boards' bounties itself.",
                );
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
            let lead = match &board.place {
                Some(place) => format!("{place} · New bounties "),
                None => "New bounties ".to_owned(),
            };
            let note = when_text(ui, &lead, board.expiry, now);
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

        if !reward_boards.is_empty() {
            ui.add_space(4.0);
            ui.weak(
                "RelicView only uses data that Digital Extremes publishes. The game picks \
                 the bounties for the boards below itself and doesn't publish them, so \
                 these show what each board can reward. If you'd like to see which \
                 bounties are up, ask DE to add them to the public world state.",
            );
            ui.add_space(4.0);
        }
        for board in reward_boards {
            show_reward_board(ui, board, state, &search, now);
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

    fn matches_any<'a>(&self, mut rewards: impl Iterator<Item = &'a str>) -> bool {
        rewards.any(|r| self.matches_reward(r))
    }
}

/// The color search matches are drawn in.
fn match_color(ui: &egui::Ui) -> Color32 {
    theme::color(ui, ColorRole::Good)
}

/// An expandable row (a bounty, a bounty level, a mission) whose rewards are shown when
/// opened. While searching, matches are starred, green and open, the rest closed; that
/// isn't remembered (the search term is part of the id), and clearing the search brings
/// back how the user left each row. Otherwise the row remembers its state under `key`,
/// starting closed.
fn reward_row(
    ui: &mut egui::Ui,
    title: String,
    key: impl std::hash::Hash + std::fmt::Debug,
    is_match: bool,
    search: &Search,
    body: impl FnOnce(&mut egui::Ui),
) {
    let header = if is_match {
        RichText::new(format!("★ {title}"))
            .color(match_color(ui))
            .strong()
    } else {
        RichText::new(title)
    };
    if search.is_active() {
        egui::CollapsingHeader::new(header)
            .id_salt((key, &search.term))
            .default_open(is_match)
            .show(ui, body);
    } else {
        sections::expandable(ui, header, key)
            .starts(sections::Start::Closed)
            .show(ui, body);
    }
}

/// "Possible rewards: a, b, c", with the matches marked. `chance` gives an item's
/// chance to show after it, if known.
fn reward_list<'a>(
    ui: &mut egui::Ui,
    lead: &str,
    rewards: impl Iterator<Item = (&'a str, Option<f64>)>,
    search: &Search,
) {
    let highlight = match_color(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(lead);
        for (i, (item, chance)) in rewards.enumerate() {
            if i > 0 {
                ui.label(", ");
            }
            if search.matches_reward(item) {
                ui.label(RichText::new(item).color(highlight).strong());
            } else {
                ui.label(item);
            }
            if let Some(chance) = chance {
                ui.label(
                    RichText::new(format!(" {}", format::percent(chance)))
                        .small()
                        .color(theme::color(ui, ColorRole::Chance)),
                );
            }
        }
    });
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
    let title = if facts.is_empty() {
        title
    } else {
        format!("{title} · {}", facts.join(" · "))
    };
    let is_match = search.matches_any(bounty.rewards.iter().map(String::as_str));
    // Remembered by the bounty's place on its board (the boards change every few hours,
    // but each place keeps its level range).
    reward_row(ui, title, ("bounty", id.0, id.1), is_match, search, |ui| {
        if bounty.rewards.is_empty() {
            ui.weak("The game state doesn't list its rewards.");
        } else {
            let rewards = bounty.rewards.iter().map(|r| (r.as_str(), None));
            reward_list(ui, "Possible rewards: ", rewards, search);
        }
    });
}

/// A board whose bounties the game picks itself: when it changes, and what each bounty
/// level or mission can reward.
fn show_reward_board(
    ui: &mut egui::Ui,
    board: &RewardBoard,
    state: &WorldState,
    search: &Search,
    now: Timestamp,
) {
    let change = state
        .board_changes
        .get(&board.syndicate)
        .filter(|t| **t > now);
    let note: WidgetText = match change {
        Some(change) => {
            let lead = format!("{} · New bounties ", board.place);
            when_text(ui, &lead, *change, now).into()
        }
        None => board.place.clone().into(),
    };
    section_with(ui, &board.title, Some(note), |ui| {
        ui.weak(match board.kind {
            BoardKind::BountyLevels => "What each bounty level can reward.",
            BoardKind::Missions => "What each Fornax mission can reward, by rotation.",
        });
        ui.add_space(4.0);
        for (i, tier) in board.tiers.iter().enumerate() {
            if i > 0 {
                ui.add_space(4.0);
            }
            show_reward_tier(ui, board, tier, search);
        }
    });
}

fn show_reward_tier(ui: &mut egui::Ui, board: &RewardBoard, tier: &RewardTier, search: &Search) {
    let is_match = search.matches_any(tier.items());
    let key = ("reward_tier", board.title.as_str(), tier.name.as_str());
    reward_row(ui, tier.name.clone(), key, is_match, search, |ui| {
        for group in &tier.groups {
            let lead = match &group.label {
                Some(label) => format!("{label}: "),
                None => "Rewards: ".to_owned(),
            };
            let rewards = group
                .rewards
                .iter()
                .map(|r| (r.item.as_str(), Some(r.chance)));
            reward_list(ui, &lead, rewards, search);
        }
    });
}
