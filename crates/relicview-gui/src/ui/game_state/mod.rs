//! The Game state page: the live game state, split into sub-tabs along the top like the
//! Arsenal and Wiki pages, with countdowns that tick every second.
//!
//! The world state is downloaded when the page is first opened, then again every 10
//! minutes while it's open, and soon after something in it runs out. In between, the
//! countdowns and cycles are worked out locally, so the page ticks without downloading
//! anything.
//!
//! Each sub-tab is its own module. To add one: add a variant to [`GameStateTab`] (and to
//! its `ALL` list, with a label), and show it in [`GameStatePage::show`].

mod bounties;
mod challenges;
mod fissures;
mod missions;
mod overview;
mod traders;

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, WidgetText, text::LayoutJob};
use jiff::Timestamp;
use relicview_core::Resurgence;
use relicview_core::worldstate::WorldState;

use super::format;
use super::nav::Nav;
use super::sections;
use super::tabs::{self, Tab};
use super::tasks::Tasks;
use super::theme::{self, ColorRole};

/// How often the world state is downloaded while the page is open.
const REFRESH_EVERY: Duration = Duration::from_secs(10 * 60);
/// The soonest a new download is tried after the last one, e.g. when something in the
/// data has run out but the API hasn't caught up yet.
const MIN_RETRY: Duration = Duration::from_secs(60);

/// The sub-tabs of the Game state page, in the order they're shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GameStateTab {
    /// Resets, cycles, events, boosters, Acolytes, news.
    #[default]
    Overview,
    /// Void Fissures, for opening relics.
    Fissures,
    /// Sortie, Archon Hunt, alerts, invasions, Kuva, Arbitration.
    Missions,
    /// Open-world bounties and syndicate missions.
    Bounties,
    /// Nightwave, the Circuit, Archimedea, Descendia, the 1999 Calendar, Conclave.
    Challenges,
    /// Varzia, Baro Ki'Teer, Darvo, Teshin.
    Traders,
}

impl Tab for GameStateTab {
    const ALL: &'static [GameStateTab] = &[
        GameStateTab::Overview,
        GameStateTab::Fissures,
        GameStateTab::Missions,
        GameStateTab::Bounties,
        GameStateTab::Challenges,
        GameStateTab::Traders,
    ];

    fn label(self) -> &'static str {
        match self {
            GameStateTab::Overview => "Overview",
            GameStateTab::Fissures => "Fissures",
            GameStateTab::Missions => "Missions",
            GameStateTab::Bounties => "Bounties",
            GameStateTab::Challenges => "Challenges",
            GameStateTab::Traders => "Traders",
        }
    }
}

#[derive(Default)]
pub struct GameStatePage {
    /// The sub-tab currently shown.
    pub current_tab: GameStateTab,
    state: Option<WorldState>,
    loading: bool,
    error: Option<String>,
    /// When the last download was started.
    requested: Option<Instant>,
    /// What the bounties the game picks itself can reward, from the drop tables.
    pub reward_boards: Vec<relicview_core::reward_boards::RewardBoard>,
    fissures: fissures::FissuresTab,
    bounties: bounties::BountiesTab,
}

impl GameStateTab {
    /// The tab named by a screenshot page like "gamestate-fissures".
    pub fn from_screenshot_page(page: &str) -> Option<GameStateTab> {
        let name = page.strip_prefix("gamestate-")?;
        GameStateTab::ALL
            .iter()
            .copied()
            .find(|tab| tab.label().eq_ignore_ascii_case(name))
    }
}

impl GameStatePage {
    /// A page that starts on `tab` (or Overview).
    pub fn with_tab(tab: Option<GameStateTab>) -> Self {
        Self {
            current_tab: tab.unwrap_or_default(),
            ..Self::default()
        }
    }

    pub fn on_loaded(&mut self, result: anyhow::Result<Box<WorldState>>) {
        self.loading = false;
        match result {
            Ok(state) => {
                self.state = Some(*state);
                self.error = None;
            }
            Err(e) => {
                tracing::warn!("{e:#}");
                self.error = Some(format!("{e:#}"));
            }
        }
    }

    /// Whether there's nothing left to wait for (for screenshots).
    pub fn is_settled(&self) -> bool {
        !self.loading
    }

    /// Download the world state if it's time to.
    fn refresh_if_due(&mut self, tasks: &Tasks, now: Timestamp) {
        if self.loading {
            return;
        }
        let something_ran_out = self
            .state
            .as_ref()
            .is_some_and(|s| s.next_expiry(s.fetched).is_some_and(|expiry| expiry <= now));
        let due = match self.requested.map(|t| t.elapsed()) {
            None => true,
            Some(elapsed) => {
                elapsed >= REFRESH_EVERY || (something_ran_out && elapsed >= MIN_RETRY)
            }
        };
        if due {
            self.loading = true;
            self.requested = Some(Instant::now());
            tasks.load_world_state();
            // From the local drop tables, so cheap: read again with each download, which
            // also picks up a new import of the drop tables.
            tasks.load_reward_boards();
        }
    }

    /// Draw the sub-tab bar and the current sub-tab. Returns a link the user clicked, if
    /// it points to another page.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        resurgence: Option<&Resurgence>,
    ) -> Option<Nav> {
        let now = Timestamp::now();
        self.refresh_if_due(tasks, now);
        // The countdowns tick.
        ui.ctx().request_repaint_after(Duration::from_secs(1));

        tabs::tab_bar(ui, "game_state_tabs", &mut self.current_tab);
        let mut nav = None;
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    self.status_line(ui, now);
                    ui.add_space(8.0);
                    // Varzia's stock comes from elsewhere, so Traders works without the
                    // world state.
                    if self.current_tab == GameStateTab::Traders {
                        nav = traders::show(ui, tasks, self.state.as_ref(), resurgence, now);
                        return;
                    }
                    let Some(state) = &self.state else {
                        if self.loading {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Downloading the game state…");
                            });
                        } else {
                            ui.weak(
                                "The game state couldn't be downloaded. It's tried again in a \
                                 minute.",
                            );
                        }
                        return;
                    };
                    match self.current_tab {
                        GameStateTab::Overview => overview::show(ui, state, now),
                        GameStateTab::Fissures => self.fissures.show(ui, &tasks.images, state, now),
                        GameStateTab::Missions => missions::show(ui, state, now),
                        GameStateTab::Bounties => {
                            self.bounties.show(ui, state, &self.reward_boards, now)
                        }
                        GameStateTab::Challenges => challenges::show(ui, state, now),
                        GameStateTab::Traders => unreachable!("shown above"),
                    }
                });
        });
        nav
    }

    /// Where the data comes from and how old it is.
    fn status_line(&self, ui: &mut egui::Ui, now: Timestamp) {
        ui.horizontal_wrapped(|ui| {
            match &self.state {
                Some(state) => {
                    let minutes = now.duration_since(state.fetched).as_secs().max(0) / 60;
                    let age = match minutes {
                        0 => "just now".to_owned(),
                        1 => "1 minute ago".to_owned(),
                        n if n < 120 => format!("{n} minutes ago"),
                        _ => format!("on {}", format::local_time(state.fetched)),
                    };
                    ui.weak(format!(
                        "Live from warframestat.us (PC), updated {age}. Times are in your \
                         time zone."
                    ));
                }
                None => {
                    ui.weak("Live from warframestat.us (PC).");
                }
            }
            if self.loading {
                ui.spinner();
            }
        });
        if let Some(e) = &self.error
            && self.state.is_some()
        {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("Couldn't update, showing the last download: {e}"),
            );
        }
    }
}

// ---- Shared by the tabs ---------------------------------------------------------------

/// The width of a "mission type / place" cell, so place names like "Beacon Shield Ring
/// (Venus)" stay on one line.
const PLACE_WIDTH: f32 = 240.0;

/// The narrowest a page can be and still get two columns from [`two_columns`].
const TWO_COLUMNS_MIN_WIDTH: f32 = 880.0;

/// Two columns of cards side by side, or one under the other on a narrow window.
fn two_columns(
    ui: &mut egui::Ui,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    if ui.available_width() < TWO_COLUMNS_MIN_WIDTH {
        left(ui);
        right(ui);
        return;
    }
    // Columns lay out "justified", which would stretch wrapped text to both edges.
    let plain = egui::Layout::top_down(egui::Align::Min);
    ui.columns_const(|[left_column, right_column]| {
        left_column.with_layout(plain, left);
        right_column.with_layout(plain, right);
    });
}

/// A titled card around one section.
fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    section_with(ui, title, None::<String>, body);
}

/// A titled card with a note next to the title, e.g. when it resets ([`when_text`]).
/// Plain text notes are in the secondary text color.
fn section_with<N: Into<WidgetText>>(
    ui: &mut egui::Ui,
    title: &str,
    note: Option<N>,
    body: impl FnOnce(&mut egui::Ui),
) {
    theme::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::card_title(ui, title));
            if let Some(note) = note {
                note_label(ui, note);
            }
        });
        ui.add_space(4.0);
        body(ui);
    });
}

/// A titled box like [`section_with`] that opens and closes (click the arrow or the
/// title) and remembers how the user left it. `id` names it for that, so it must stay
/// the same between runs even if the title changes (e.g. with the season).
fn collapsible_with<N: Into<WidgetText>>(
    ui: &mut egui::Ui,
    id: &str,
    title: &str,
    note: Option<N>,
    body: impl FnOnce(&mut egui::Ui),
) {
    let title = theme::card_title(ui, title);
    collapsible_card(ui, id, title, note, body);
}

/// [`collapsible_with`] with a title styled by the caller, e.g. in a relic tier's color.
fn collapsible_card<N: Into<WidgetText>>(
    ui: &mut egui::Ui,
    id: &str,
    title: RichText,
    note: Option<N>,
    body: impl FnOnce(&mut egui::Ui),
) {
    theme::card(ui, |ui| {
        sections::with_header(
            ui,
            ("game_state", id),
            sections::Start::AsSetting,
            |ui| {
                let title = ui.add(egui::Label::new(title).sense(egui::Sense::click()));
                if let Some(note) = note {
                    note_label(ui, note);
                }
                title
            },
            |ui| {
                ui.add_space(4.0);
                body(ui);
            },
        );
    });
}

/// [`collapsible_with`] without a note, named by its title.
fn collapsible(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    collapsible_with(ui, title, title, None::<String>, body);
}

/// A note beside a card's title: plain text in the secondary color, colored text as it is.
fn note_label(ui: &mut egui::Ui, note: impl Into<WidgetText>) {
    match note.into() {
        WidgetText::Text(text) => {
            ui.weak(text);
        }
        colored => {
            ui.label(colored);
        }
    }
}

/// `lead` and "Mon Dec 28, 17:00" in the secondary text color, then "· in 3d 20h" in the
/// countdown color ([`theme::countdown`]): the warning color once it's under an hour.
fn when_text(ui: &egui::Ui, lead: &str, at: Timestamp, now: Timestamp) -> LayoutJob {
    let secondary = theme::color(ui, ColorRole::SecondaryText);
    let mut job = LayoutJob::default();
    let mut add = |text: String, color: Color32| {
        RichText::new(text).color(color).append_to(
            &mut job,
            ui.style(),
            egui::FontSelection::Default,
            egui::Align::Center,
        );
    };
    add(format!("{lead}{} · ", format::local_time(at)), secondary);
    add(
        format!("in {}", format::countdown(now, at)),
        theme::countdown(ui, now, at),
    );
    job
}

/// "Ends Mon Dec 28, 17:00 · in 3d 20h" as [`when_text`], or nothing without a time.
fn ends(ui: &egui::Ui, at: Option<Timestamp>, now: Timestamp) -> LayoutJob {
    match at {
        Some(at) => when_text(ui, "Ends ", at, now),
        None => LayoutJob::default(),
    }
}

/// A weak "Nothing right now." style line.
fn none_now(ui: &mut egui::Ui, text: &str) {
    ui.weak(text);
}
