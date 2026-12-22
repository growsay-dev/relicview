//! Navigation between pages, and the collapsible sidebar.

use eframe::egui::{self, Align2, FontId, Rect, Sense, pos2, vec2};

use super::icons::{self, Icon};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// Prime warframes and weapons, one sub-tab per kind.
    Arsenal,
    Relics,
    Search,
    Wiki,
    Settings,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::Arsenal,
        Page::Relics,
        Page::Search,
        Page::Wiki,
        Page::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Arsenal => "Arsenal",
            Page::Relics => "Relics",
            Page::Search => "Search",
            Page::Wiki => "Wiki",
            Page::Settings => "Settings",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Arsenal => Icon::Warframe,
            Page::Relics => Icon::Relic,
            Page::Search => Icon::Search,
            Page::Wiki => Icon::Wiki,
            Page::Settings => Icon::Settings,
        }
    }
}

/// A request from one page to show something on another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nav {
    /// A Prime warframe or weapon in its Arsenal tab, e.g. "Volt Prime".
    Prime(String),
    Relic(String),
    /// A resource on the Wiki's Resources tab, e.g. "Neurodes".
    Resource(String),
}

pub const COLLAPSED_WIDTH: f32 = 46.0;
pub const EXPANDED_WIDTH: f32 = 150.0;
const ROW_HEIGHT: f32 = 34.0;
const ICON_SIZE: f32 = 20.0;
const HISTORY_ROW_HEIGHT: f32 = 26.0;
const HISTORY_ICON_SIZE: f32 = 14.0;

/// What the user did in the sidebar this frame.
#[derive(Default)]
pub struct SidebarAction {
    pub page: Option<Page>,
    pub toggle: bool,
    pub back: bool,
    pub forward: bool,
}

/// Whether the Back and Forward buttons have anywhere to go.
pub struct HistoryButtons {
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

/// `expansion` runs from 0 (collapsed) to 1 (expanded) and is animated by the caller.
pub fn sidebar(
    ui: &mut egui::Ui,
    current: Page,
    expansion: f32,
    history: HistoryButtons,
) -> SidebarAction {
    let mut action = SidebarAction::default();
    ui.add_space(6.0);

    let tip = if expansion > 0.5 {
        "Collapse sidebar"
    } else {
        "Expand sidebar"
    };
    if row(ui, Icon::Menu, "RelicView", false, expansion, true)
        .on_hover_text(tip)
        .clicked()
    {
        action.toggle = true;
    }
    (action.back, action.forward) = history_row(ui, history);
    ui.add_space(4.0);

    for page in Page::ALL {
        let mut resp = row(
            ui,
            page.icon(),
            page.label(),
            page == current,
            expansion,
            false,
        );
        if expansion < 0.5 {
            resp = resp.on_hover_text(page.label());
        }
        if resp.clicked() {
            action.page = Some(page);
        }
    }
    action
}

/// Small Back and Forward buttons side by side. They fit the collapsed width, so they
/// stay put while the sidebar expands. Returns which was clicked: (back, forward).
fn history_row(ui: &mut egui::Ui, history: HistoryButtons) -> (bool, bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let back = history_button(
            ui,
            Icon::Back,
            history.can_go_back,
            "Back (Alt+←, or the mouse's back button)",
        );
        let forward = history_button(
            ui,
            Icon::Forward,
            history.can_go_forward,
            "Forward (Alt+→, or the mouse's forward button)",
        );
        (back, forward)
    })
    .inner
}

/// One of the two history buttons: half the collapsed sidebar wide, grayed out when
/// there's nowhere to go. Returns whether it was clicked.
fn history_button(ui: &mut egui::Ui, icon: Icon, enabled: bool, tip: &str) -> bool {
    let size = vec2(COLLAPSED_WIDTH / 2.0, HISTORY_ROW_HEIGHT);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = resp.on_hover_text(tip);
    let visuals = ui.style().interact(&resp);
    let painter = ui.painter_at(rect);
    if enabled && resp.hovered() {
        painter.rect_filled(rect.shrink(2.0), 5.0, visuals.weak_bg_fill);
    }
    let color = if enabled {
        visuals.fg_stroke.color
    } else {
        visuals.fg_stroke.color.gamma_multiply(0.3)
    };
    let icon_rect =
        Rect::from_center_size(rect.center(), vec2(HISTORY_ICON_SIZE, HISTORY_ICON_SIZE));
    icons::paint(&painter, icon_rect, icon, color);
    resp.clicked()
}

/// One sidebar row: icon always, label when expanded. The whole row is the button.
fn row(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    expansion: f32,
    heading: bool,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let visuals = ui.style().interact_selectable(&resp, selected);
    let painter = ui.painter_at(rect);
    if selected || resp.hovered() {
        painter.rect_filled(rect.shrink2(vec2(4.0, 2.0)), 6.0, visuals.weak_bg_fill);
    }
    let color = visuals.fg_stroke.color;
    // Icon centered in the collapsed width, so it stays put while the panel animates.
    let icon_center = pos2(rect.left() + COLLAPSED_WIDTH / 2.0, rect.center().y);
    icons::paint(
        &painter,
        Rect::from_center_size(icon_center, vec2(ICON_SIZE, ICON_SIZE)),
        icon,
        color,
    );
    if expansion > 0.3 {
        let alpha = ((expansion - 0.3) / 0.7).clamp(0.0, 1.0);
        let size = if heading { 17.0 } else { 15.0 };
        painter.text(
            pos2(rect.left() + COLLAPSED_WIDTH, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(size),
            color.gamma_multiply(alpha),
        );
    }
    resp
}
