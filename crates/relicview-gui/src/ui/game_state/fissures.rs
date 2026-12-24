//! Fissures: the open Void Fissures, grouped by relic tier in collapsible sections with
//! the tier's relic beside them. Two independent filters: which kinds (normal, Steel
//! Path, Void Storm) and which tiers are shown.

use eframe::egui::{self, RichText};
use jiff::Timestamp;
use relicview_core::Refinement;
use relicview_core::worldstate::{Fissure, FissureKind, FissureTier, WorldState};

use super::{PLACE_WIDTH, collapsible_card, none_now};
use crate::ui::format;
use crate::ui::images::{self, ImageCache};
use crate::ui::theme::{self, ColorRole};

/// How big the relic picture beside each tier is.
const RELIC_SIZE: f32 = 96.0;
/// Omnia fissures take any relic, so they show the four tiers' relics smaller.
const SMALL_RELIC_SIZE: f32 = 46.0;

/// The filters, kept while the app runs.
pub(super) struct FissuresTab {
    /// Which kinds are shown, in [`FissureKind::ALL`] order.
    kinds_shown: [bool; FissureKind::ALL.len()],
    /// Which tiers are shown, in [`FissureTier::ALL`] order.
    tiers_shown: [bool; FissureTier::ALL.len()],
}

impl Default for FissuresTab {
    fn default() -> Self {
        Self {
            kinds_shown: [true; FissureKind::ALL.len()],
            tiers_shown: [true; FissureTier::ALL.len()],
        }
    }
}

impl FissuresTab {
    fn is_kind_shown(&self, kind: FissureKind) -> bool {
        let index = FissureKind::ALL.iter().position(|k| *k == kind);
        index.is_some_and(|i| self.kinds_shown[i])
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        images: &ImageCache,
        state: &WorldState,
        now: Timestamp,
    ) {
        self.filters(ui);
        ui.weak(
            "Open relics of a tier in its fissures; Omnia fissures take any relic. Some \
             locations come through as internal codes (like TauNode155).",
        );
        ui.add_space(8.0);

        let open: Vec<&Fissure> = state
            .open_fissures(now)
            .filter(|f| self.is_kind_shown(f.kind))
            .collect();
        let mut any_shown = false;
        for (tier, shown) in FissureTier::ALL.into_iter().zip(self.tiers_shown) {
            let fissures: Vec<&Fissure> = open.iter().copied().filter(|f| f.tier == tier).collect();
            if !shown || fissures.is_empty() {
                continue;
            }
            any_shown = true;
            tier_section(ui, images, tier, &fissures, now);
        }
        if !any_shown {
            none_now(ui, "No open fissures match the filters.");
        }
    }

    /// The two rows of checkboxes, lined up in a grid.
    fn filters(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("fissure_filters")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label("Kinds:");
                ui.horizontal_wrapped(|ui| {
                    for (kind, shown) in FissureKind::ALL.iter().zip(&mut self.kinds_shown) {
                        ui.checkbox(shown, kind.label());
                    }
                });
                ui.end_row();
                ui.label("Relics:");
                ui.horizontal_wrapped(|ui| {
                    for (tier, shown) in FissureTier::ALL.iter().zip(&mut self.tiers_shown) {
                        let label = RichText::new(tier.label()).color(
                            theme::tier(ui, tier.label()).unwrap_or(ui.visuals().text_color()),
                        );
                        ui.checkbox(shown, label);
                    }
                    ui.add_space(8.0);
                    if ui.small_button("All").clicked() {
                        self.tiers_shown = [true; FissureTier::ALL.len()];
                    }
                    if ui.small_button("None").clicked() {
                        self.tiers_shown = [false; FissureTier::ALL.len()];
                    }
                });
                ui.end_row();
            });
    }
}

/// One tier's box: a header that opens and closes it, then the fissures with the
/// tier's relic on the right.
fn tier_section(
    ui: &mut egui::Ui,
    images: &ImageCache,
    tier: FissureTier,
    fissures: &[&Fissure],
    now: Timestamp,
) {
    let open = match fissures.len() {
        1 => "1 open".to_owned(),
        n => format!("{n} open"),
    };
    let id = format!("fissures_{}", tier.label());
    let mut title = theme::card_title(ui, tier.label());
    if let Some(color) = theme::tier(ui, tier.label()) {
        title = title.color(color);
    }
    collapsible_card(ui, &id, title, Some(open), |ui| {
        ui.horizontal_top(|ui| {
            let picture_width = RELIC_SIZE + 8.0;
            let list_width = (ui.available_width() - picture_width).max(PLACE_WIDTH);
            ui.allocate_ui(egui::vec2(list_width, 0.0), |ui| {
                ui.set_min_width(list_width);
                fissure_grid(ui, tier, fissures, now);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                relic_picture(ui, images, tier);
            });
        });
    });
}

fn fissure_grid(ui: &mut egui::Ui, tier: FissureTier, fissures: &[&Fissure], now: Timestamp) {
    egui::Grid::new(("fissures", tier.label()))
        .num_columns(4)
        .min_col_width(90.0)
        .spacing([20.0, 6.0])
        .striped(true)
        .show(ui, |ui| {
            for fissure in fissures {
                ui.vertical(|ui| {
                    ui.set_min_width(PLACE_WIDTH);
                    ui.strong(&fissure.mission_type);
                    ui.label(&fissure.node);
                });
                let enemy = fissure.enemy.as_deref().unwrap_or("");
                match theme::faction(ui, enemy) {
                    Some(color) => ui.label(RichText::new(enemy).color(color)),
                    None => ui.label(enemy),
                };
                match fissure.kind {
                    FissureKind::Normal => ui.label(""),
                    FissureKind::SteelPath => {
                        theme::badge(ui, "Steel Path", theme::color(ui, ColorRole::Warning))
                    }
                    FissureKind::VoidStorm => {
                        theme::badge(ui, "Void Storm", theme::color(ui, ColorRole::Link))
                    }
                };
                ui.label(
                    RichText::new(format!(
                        "Ends in {}",
                        format::countdown(now, fissure.expiry)
                    ))
                    .color(theme::countdown(ui, now, fissure.expiry)),
                );
                ui.end_row();
            }
        });
}

/// The tier's relic (Intact). Omnia fissures take any relic, so they get the four
/// star-chart tiers' relics in a square.
fn relic_picture(ui: &mut egui::Ui, images: &ImageCache, tier: FissureTier) {
    let picture =
        |tier: FissureTier| relicview_core::images::relic_icon(tier.label(), Refinement::Intact);
    if tier != FissureTier::Omnia {
        images::show(ui, images, picture(tier).as_deref(), RELIC_SIZE);
        return;
    }
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        let rows = [
            [FissureTier::Lith, FissureTier::Meso],
            [FissureTier::Neo, FissureTier::Axi],
        ];
        for row in rows {
            ui.horizontal(|ui| {
                for tier in row {
                    images::show(ui, images, picture(tier).as_deref(), SMALL_RELIC_SIZE);
                }
            });
        }
    });
}
