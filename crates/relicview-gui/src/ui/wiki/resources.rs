//! The Wiki's "Resources" tab: every crafting resource, where it drops (planets, mission
//! rewards, enemies) and which Prime warframe and weapon parts need it.
//!
//! Where the data comes from is explained in `relicview_core::resources`.

use eframe::egui::{self, RichText};
use relicview_core::{ResourceDetail, ResourceMissionDrop, ResourceSummary};

use crate::ui::farming;
use crate::ui::format;
use crate::ui::images;
use crate::ui::nav::Nav;
use crate::ui::sections;
use crate::ui::tasks::Tasks;
use crate::ui::theme::{self, ColorRole};

/// Icon sizes, in points.
const LIST_ICON_SIZE: f32 = 26.0;
const HEADING_ICON_SIZE: f32 = 64.0;

/// Text sizes next to the icons, a little bigger than normal text so the two line up.
const LIST_TEXT_SIZE: f32 = 15.0;
const HEADING_TEXT_SIZE: f32 = 24.0;
const SECTION_TITLE_SIZE: f32 = 17.0;

#[derive(Default)]
pub struct ResourcesPage {
    list: Vec<ResourceSummary>,
    filter: String,
    /// "Used in Prime parts" checked: only resources a Prime part needs.
    only_used: bool,
    pub selected: Option<String>,
    detail: Option<ResourceDetail>,
    loading: bool,
    error: Option<String>,
    /// Name from another page, selected once the list has loaded.
    pending: Option<String>,
}

impl ResourcesPage {
    /// `pending` is selected once the list has loaded (from `--resource`).
    pub fn with_pending(pending: Option<String>) -> Self {
        Self {
            pending,
            ..Default::default()
        }
    }

    pub fn on_list(&mut self, list: Vec<ResourceSummary>, tasks: &Tasks) {
        self.list = list;
        if let Some(name) = self.pending.take() {
            self.select(&name, tasks);
        }
    }

    pub fn on_detail(&mut self, resource: String, result: anyhow::Result<Box<ResourceDetail>>) {
        if self.selected.as_ref() != Some(&resource) {
            return;
        }
        self.loading = false;
        match result {
            Ok(d) => {
                self.detail = Some(*d);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    /// Select a resource by name, ignoring case. Waits for the list if needed.
    pub fn select(&mut self, name: &str, tasks: &Tasks) {
        if self.list.is_empty() {
            self.pending = Some(name.to_owned());
            return;
        }
        let wanted = name.trim().to_lowercase();
        let Some(found) = self.list.iter().find(|r| r.name.to_lowercase() == wanted) else {
            self.error = Some(format!("no resource named `{name}`"));
            return;
        };
        if self.selected.as_ref() == Some(&found.name) {
            return;
        }
        self.selected = Some(found.name.clone());
        self.detail = None;
        self.reload(tasks);
    }

    pub fn reload(&mut self, tasks: &Tasks) {
        if let Some(r) = self.selected.clone() {
            self.loading = true;
            tasks.load_resource(r);
        }
    }

    pub fn is_settled(&self) -> bool {
        !self.loading
            && self.pending.is_none()
            && (self.selected.is_none() || self.detail.is_some())
    }

    pub fn show(&mut self, ui: &mut egui::Ui, tasks: &Tasks) -> Option<Nav> {
        egui::Panel::left("resource_list")
            .resizable(true)
            .default_size(210.0)
            .show(ui, |ui| self.show_list(ui, tasks));
        egui::CentralPanel::default()
            .show(ui, |ui| self.show_detail(ui, tasks))
            .inner
    }

    fn show_list(&mut self, ui: &mut egui::Ui, tasks: &Tasks) {
        ui.add_space(6.0);
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter resources"));
        ui.checkbox(&mut self.only_used, "Used in Prime parts")
            .on_hover_text("Only resources that a Prime warframe or weapon part needs");
        ui.add_space(4.0);

        let filter = self.filter.trim().to_lowercase();
        let visible: Vec<&ResourceSummary> = self
            .list
            .iter()
            .filter(|r| !self.only_used || r.used_in > 0)
            .filter(|r| r.name.to_lowercase().contains(&filter))
            .collect();

        let mut clicked = None;
        let row_height = LIST_ICON_SIZE.max(ui.spacing().interact_size.y);
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            row_height,
            visible.len(),
            |ui, range| {
                // Rows must stay one line high for show_rows; long names are cut with "…".
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                if self.list.is_empty() {
                    ui.weak("No resources yet. Drop data is downloading…");
                }
                for resource in &visible[range] {
                    let selected = self.selected.as_ref() == Some(&resource.name);
                    let resp = ui
                        .horizontal(|ui| {
                            let icon = tasks.images.resource_icon_name(&resource.name);
                            images::show(ui, &tasks.images, icon.as_deref(), LIST_ICON_SIZE);
                            let text = RichText::new(&resource.name).size(LIST_TEXT_SIZE);
                            ui.selectable_label(selected, text)
                        })
                        .inner;
                    let resp = match resource.used_in {
                        0 => resp,
                        1 => resp.on_hover_text("Used in 1 Prime part"),
                        n => resp.on_hover_text(format!("Used in {n} Prime parts")),
                    };
                    if resp.clicked() && !selected {
                        clicked = Some(resource.name.clone());
                    }
                }
            },
        );
        if let Some(name) = clicked {
            self.select(&name, tasks);
        }
    }

    fn show_detail(&self, ui: &mut egui::Ui, tasks: &Tasks) -> Option<Nav> {
        let Some(name) = &self.selected else {
            ui.centered_and_justified(|ui| ui.weak("Select a resource."));
            return None;
        };
        let detail = self.detail.as_ref().filter(|d| &d.name == name);
        ui.horizontal(|ui| {
            let icon = tasks.images.resource_icon_name(name);
            images::show(ui, &tasks.images, icon.as_deref(), HEADING_ICON_SIZE);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(name)
                            .size(HEADING_TEXT_SIZE)
                            .strong()
                            .color(theme::color(ui, ColorRole::Heading)),
                    );
                    if self.loading {
                        ui.spinner();
                    }
                });
                if let Some(description) = detail.and_then(|d| d.description.as_ref()) {
                    ui.label(description);
                }
            });
        });
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        let d = detail?;

        ui.add_space(6.0);
        let mut nav = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                where_to_farm_section(ui, d);
                planets_section(ui, d);
                nav = used_in_section(ui, d);
                missions_section(ui, d);
                enemies_section(ui, d);
                ui.weak(
                    "Mission chances are per reward, enemy chances per kill. Which enemies \
                     appear in which missions isn't in the drop data, so the two can't be \
                     combined.",
                );
            });
        nav
    }
}

/// A card with a large title, like the parts on an Arsenal page.
fn section<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    theme::card(ui, add_contents)
}

fn section_title(ui: &egui::Ui, text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size(SECTION_TITLE_SIZE)
        .color(theme::color(ui, ColorRole::Heading))
}

/// The suggested place to farm it, as on Prime parts, and the same among the
/// preferred mission types.
fn where_to_farm_section(ui: &mut egui::Ui, d: &ResourceDetail) {
    section(ui, |ui| {
        ui.label(section_title(ui, "Where to farm"));
        let no_preferred = if d.preferred_types.is_empty() {
            "Set preferred mission types in Settings."
        } else {
            "No Dark Sector or mission reward of your preferred mission types gives it."
        };
        egui::Grid::new("resource_where_to_farm")
            .num_columns(2)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for (label, spot, missing) in [
                    (
                        "Suggested",
                        &d.suggested,
                        "No Dark Sector or mission reward gives it.",
                    ),
                    ("Preferred", &d.preferred, no_preferred),
                ] {
                    ui.strong(label);
                    match spot {
                        Some(spot) => farming::resource_spot(ui, spot, &d.name),
                        None => {
                            ui.weak(missing);
                        }
                    }
                    ui.end_row();
                }
            });
    });
}

fn planets_section(ui: &mut egui::Ui, d: &ResourceDetail) {
    section(ui, |ui| {
        ui.label(section_title(ui, "Planets"));
        match &d.planet_rarity {
            Some(rarity) => {
                ui.label(format!(
                    "A {} resource: enemies and containers drop it on {}.",
                    rarity.to_lowercase(),
                    d.planets.join(", ")
                ));
                ui.weak(
                    "There's no data on how often each planet drops it, so they aren't ranked.",
                );
                dark_sectors_table(ui, d);
            }
            None => {
                ui.weak("Not a planet resource: it comes from the missions and enemies below.");
            }
        }
    });
}

/// The Dark Sector missions on the resource's planets, suggested one first. Every
/// mission on those planets drops it, and Dark Sectors add to resource drop chance.
fn dark_sectors_table(ui: &mut egui::Ui, d: &ResourceDetail) {
    ui.add_space(6.0);
    if d.dark_sectors.is_empty() {
        ui.weak("None of these planets has a Dark Sector.");
        return;
    }
    ui.strong("Dark Sectors on these planets");
    ui.weak(
        "Dark Sector missions add to resource drop chance. Suggested first: Survival, \
         since it lasts as long as you like, then the biggest bonus. Your preferred \
         mission types are in bold.",
    );
    egui::Grid::new("resource_dark_sectors_grid")
        .striped(true)
        .num_columns(5)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            for h in ["Mission", "Planet", "Type", "Resource bonus", "Enemy level"] {
                ui.strong(h);
            }
            ui.end_row();
            for dark_sector in &d.dark_sectors {
                let preferred = d.preferred_types.contains(&dark_sector.game_mode);
                let text = |s: &str| {
                    if preferred {
                        RichText::new(s).strong()
                    } else {
                        RichText::new(s)
                    }
                };
                ui.label(text(&dark_sector.node));
                ui.label(text(&dark_sector.planet));
                ui.label(text(&format!("Dark Sector {}", dark_sector.game_mode)));
                ui.label(text(&format!(
                    "+{}% drop chance",
                    dark_sector.resource_bonus
                )));
                let levels = match dark_sector.levels {
                    Some(l) => format!("{}–{}", l.min, l.max),
                    None => "Unknown".to_owned(),
                };
                ui.label(text(&levels));
                ui.end_row();
            }
        });
}

/// Returns the Prime to open if one was clicked.
fn used_in_section(ui: &mut egui::Ui, d: &ResourceDetail) -> Option<Nav> {
    section(ui, |ui| {
        let title = section_title(ui, format!("Used in ({})", d.used_in.len()));
        if d.used_in.is_empty() {
            ui.label(title);
            ui.weak("No Prime warframe or weapon part needs it.");
            return None;
        }
        sections::expandable(ui, title, "resource_used_in")
            .show(ui, |ui| {
                let mut nav = None;
                egui::Grid::new("resource_used_in_grid")
                    .striped(true)
                    .num_columns(3)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        for h in ["Prime", "Part", "Amount"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for u in &d.used_in {
                            let link = ui.link(&u.prime).on_hover_text("Open in Arsenal");
                            if link.clicked() {
                                nav = Some(Nav::Prime(u.prime.clone()));
                            }
                            ui.label(&u.part);
                            ui.label(format::count(u.count));
                            ui.end_row();
                        }
                    });
                nav
            })
            .body_returned
            .flatten()
    })
}

fn missions_section(ui: &mut egui::Ui, d: &ResourceDetail) {
    section(ui, |ui| {
        let title = section_title(ui, format!("Mission rewards ({})", d.missions.len()));
        if d.missions.is_empty() {
            ui.label(title);
            ui.weak("No mission reward is this resource.");
            return;
        }
        sections::expandable(ui, title, "resource_missions").show(ui, |ui| {
            ui.weak(
                "Highest chance first. Chance is per reward and adds up every stack size; \
                 average is how much one reward gives on average. Your preferred mission \
                 types are in bold.",
            );
            egui::Grid::new("resource_missions_grid")
                .striped(true)
                .num_columns(7)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for h in [
                        "Mission", "Planet", "Type", "Rotation", "Chance", "Amounts", "Average",
                    ] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for drop in &d.missions {
                        let preferred = d.preferred_types.contains(&drop.mission.game_mode);
                        mission_row(ui, drop, preferred);
                        ui.end_row();
                    }
                });
        });
    });
}

fn mission_row(ui: &mut egui::Ui, drop: &ResourceMissionDrop, preferred: bool) {
    let m = &drop.mission;
    let text = |s: &str| {
        if preferred {
            RichText::new(s).strong()
        } else {
            RichText::new(s)
        }
    };
    ui.label(text(&m.node));
    ui.label(text(&m.planet));
    let mode = ui.label(text(&m.game_mode));
    if preferred {
        mode.on_hover_text("One of your preferred mission types");
    }
    let rotation = m.rotation.as_deref().unwrap_or("End of mission");
    ui.label(text(rotation))
        .on_hover_text(format::rotation_hint(&m.game_mode, m.rotation.as_deref()));
    ui.label(text(&format::percent(m.chance)));

    // "1 or 2", with each stack size's own chance in the tooltip.
    let amounts: Vec<String> = drop
        .stacks
        .iter()
        .map(|s| format::count(s.amount))
        .collect();
    let breakdown: Vec<String> = drop
        .stacks
        .iter()
        .map(|s| {
            format!(
                "{}: {} per reward",
                format::count(s.amount),
                format::percent(s.chance)
            )
        })
        .collect();
    ui.label(text(&amounts.join(" or ")))
        .on_hover_text(breakdown.join("\n"));
    ui.label(text(&format!("{:.2}", drop.expected_amount)))
        .on_hover_text("Average amount per reward");
}

fn enemies_section(ui: &mut egui::Ui, d: &ResourceDetail) {
    section(ui, |ui| {
        let title = section_title(ui, format!("Enemy drops ({})", d.enemies.len()));
        if d.enemies.is_empty() {
            ui.label(title);
            ui.weak("No enemy is listed as dropping it.");
            return;
        }
        sections::expandable(ui, title, "resource_enemies").show(ui, |ui| {
            egui::Grid::new("resource_enemies_grid")
                .striped(true)
                .num_columns(2)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    ui.strong("Enemy");
                    ui.strong("Chance per kill");
                    ui.end_row();
                    for e in &d.enemies {
                        ui.label(&e.enemy);
                        ui.label(format::percent(e.chance));
                        ui.end_row();
                    }
                });
        });
    });
}
