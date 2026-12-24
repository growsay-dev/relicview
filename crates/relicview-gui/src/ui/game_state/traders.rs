//! Traders: Varzia's Prime Resurgence (with pictures), Baro Ki'Teer, Darvo's daily deal
//! and Teshin's Steel Path Honors.

use eframe::egui::{self, RichText};
use jiff::Timestamp;
use relicview_core::Resurgence;
use relicview_core::worldstate::{SteelPathHonors, VoidTrader, WorldState};

use super::{ends, section, section_with, when};
use crate::ui::format;
use crate::ui::images;
use crate::ui::nav::Nav;
use crate::ui::sections;
use crate::ui::tasks::Tasks;
use crate::ui::theme;

const PORTRAIT_SIZE: f32 = 96.0;

pub(super) fn show(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    state: Option<&WorldState>,
    resurgence: Option<&Resurgence>,
    now: Timestamp,
) -> Option<Nav> {
    let nav = resurgence_section(ui, tasks, resurgence, now);
    let Some(state) = state else {
        ui.weak("Baro Ki'Teer, Darvo and Teshin appear once the game state is downloaded.");
        return nav;
    };
    for trader in &state.void_traders {
        void_trader(ui, trader, now);
    }
    if !state.daily_deals.is_empty() {
        section(ui, "Darvo's daily deal", |ui| {
            for deal in &state.daily_deals {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&deal.item);
                    match (deal.sale_price, deal.original_price) {
                        (Some(sale), Some(original)) => {
                            ui.label(format!("{sale} platinum (was {original})"))
                        }
                        (Some(sale), None) => ui.label(format!("{sale} platinum")),
                        _ => ui.label(""),
                    };
                    if let Some(discount) = deal.discount {
                        ui.label(format!("{discount}% off"));
                    }
                });
                if let (Some(sold), Some(total)) = (deal.sold, deal.total) {
                    ui.weak(format!("{sold} of {total} sold"));
                }
                ui.weak(ends(Some(deal.expiry), now));
            }
        });
    }
    if let Some(honors) = &state.steel_path {
        steel_path(ui, honors, now);
    }
    nav
}

fn resurgence_section(
    ui: &mut egui::Ui,
    tasks: &Tasks,
    resurgence: Option<&Resurgence>,
    now: Timestamp,
) -> Option<Nav> {
    let gold = theme::resurgence(ui);
    let mut nav = None;
    egui::Frame::group(ui.style())
        .stroke(egui::Stroke::new(1.5, gold))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Prime Resurgence")
                    .heading()
                    .size(18.0)
                    .color(gold),
            );
            ui.add_space(4.0);
            let Some(r) = resurgence else {
                ui.weak("No Prime Resurgence rotation is known right now.");
                return;
            };
            ui.label(format!(
                "Varzia at {}. The rotation changes {}.",
                r.location,
                when(r.expiry, now)
            ));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for prime in r.warframes.iter().chain(&r.weapons) {
                    ui.vertical(|ui| {
                        ui.set_width(PORTRAIT_SIZE + 24.0);
                        let picture = tasks.images.portrait_name(prime);
                        images::show(ui, &tasks.images, picture.as_deref(), PORTRAIT_SIZE);
                        let link = ui
                            .link(RichText::new(prime).color(gold))
                            .on_hover_text("Open in the Arsenal");
                        if link.clicked() {
                            nav = Some(Nav::Prime(prime.clone()));
                        }
                    });
                }
            });
        });
    ui.add_space(8.0);
    nav
}

fn void_trader(ui: &mut egui::Ui, trader: &VoidTrader, now: Timestamp) {
    let here = trader.arrives <= now && now < trader.leaves;
    let note = if here {
        format!(
            "At {} · leaves {}",
            trader.location,
            when(trader.leaves, now)
        )
    } else {
        format!(
            "Arrives at {} {}",
            trader.location,
            when(trader.arrives, now)
        )
    };
    section_with(ui, "Baro Ki'Teer", Some(note), |ui| {
        if trader.stock.is_empty() {
            ui.weak("What he brings shows here once he arrives.");
            return;
        }
        egui::Grid::new(("baro", trader.arrives.as_second()))
            .num_columns(3)
            .spacing([24.0, 4.0])
            .striped(true)
            .show(ui, |ui| {
                for item in &trader.stock {
                    ui.label(&item.name);
                    ui.label(
                        item.ducats
                            .map(|d| format!("{d} ducats"))
                            .unwrap_or_default(),
                    );
                    ui.label(
                        item.credits
                            .map(|c| format!("{} credits", format::count(c)))
                            .unwrap_or_default(),
                    );
                    ui.end_row();
                }
            });
    });
}

fn steel_path(ui: &mut egui::Ui, honors: &SteelPathHonors, now: Timestamp) {
    section(ui, "Teshin's Steel Path Honors", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("This week:");
            ui.strong(&honors.reward);
            if let Some(cost) = honors.cost {
                ui.label(format!("for {cost} Steel Essence"));
            }
        });
        ui.weak(format!("Changes {}", when(honors.expiry, now)));
        if !honors.rotation.is_empty() {
            ui.add_space(4.0);
            sections::expandable(ui, "The whole rotation", "teshin_rotation")
                .starts(sections::Start::Closed)
                .show(ui, |ui| {
                    // The rotation repeats, so it's shown from this week's reward on.
                    let start = honors
                        .rotation
                        .iter()
                        .position(|(name, _)| *name == honors.reward)
                        .unwrap_or(0);
                    let in_order = honors.rotation[start..]
                        .iter()
                        .chain(&honors.rotation[..start]);
                    for (week, (name, cost)) in in_order.enumerate() {
                        let price = cost.map(|c| format!(" · {c} Steel Essence"));
                        let label = match week {
                            0 => format!("This week: {name}{}", price.unwrap_or_default()),
                            1 => format!("Next week: {name}{}", price.unwrap_or_default()),
                            n => format!("In {n} weeks: {name}{}", price.unwrap_or_default()),
                        };
                        ui.label(label);
                    }
                });
        }
        if !honors.evergreens.is_empty() {
            sections::expandable(ui, "Always for sale", "teshin_evergreens")
                .starts(sections::Start::Closed)
                .show(ui, |ui| {
                    for (name, cost) in &honors.evergreens {
                        match cost {
                            Some(cost) => ui.label(format!("{name} · {cost} Steel Essence")),
                            None => ui.label(name),
                        };
                    }
                });
        }
    });
}
