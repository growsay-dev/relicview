//! Navigation between pages, and the collapsible sidebar.

use eframe::egui::{self, Align2, FontId, Rect, Sense, pos2, vec2};

use super::icons::{self, Icon};
use super::shared_lib::theme::{self, ColorRole};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// Prime warframes and weapons, one sub-tab per kind.
    Arsenal,
    Relics,
    /// Prime Resurgence, resets, day/night cycles and events.
    GameState,
    Search,
    Wiki,
    Settings,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Arsenal,
        Page::Relics,
        Page::GameState,
        Page::Search,
        Page::Wiki,
        Page::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Arsenal => "Arsenal",
            Page::Relics => "Relics",
            Page::GameState => "Game state",
            Page::Search => "Search",
            Page::Wiki => "Wiki",
            Page::Settings => "Settings",
        }
    }

    /// The page's own color, for its icon and its highlight in the sidebar.
    pub fn color_role(self) -> ColorRole {
        match self {
            Page::Arsenal => ColorRole::PageArsenal,
            Page::Relics => ColorRole::PageRelics,
            Page::GameState => ColorRole::PageGameState,
            Page::Search => ColorRole::PageSearch,
            Page::Wiki => ColorRole::PageWiki,
            Page::Settings => ColorRole::PageSettings,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Arsenal => Icon::Warframe,
            Page::Relics => Icon::Relic,
            Page::GameState => Icon::Clock,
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
/// Wide enough for "RelicView" with Back and Forward beside it.
pub const EXPANDED_WIDTH: f32 = 180.0;
const ROW_HEIGHT: f32 = 34.0;
const ICON_SIZE: f32 = 20.0;
const HISTORY_ROW_HEIGHT: f32 = 26.0;
const HISTORY_ICON_SIZE: f32 = 14.0;
/// The gap between the Back and Forward buttons and the sidebar's edge, when expanded.
const HISTORY_RIGHT_MARGIN: f32 = 4.0;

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
    // Collapsed, Back and Forward sit in a row of their own under the menu button.
    // Expanded, they move up to the right of "RelicView", and the row they left closes
    // up. In between they slide, following the animation.
    let full_width = ui.available_width();
    let arrows_size = vec2(COLLAPSED_WIDTH, HISTORY_ROW_HEIGHT);
    let header_width = full_width - (arrows_size.x + HISTORY_RIGHT_MARGIN) * expansion;
    let header = row(
        ui,
        Icon::Menu,
        "RelicView",
        RowLook::Header,
        expansion,
        header_width,
    );
    if header.clone().on_hover_text(tip).clicked() {
        action.toggle = true;
    }
    let below_header = pos2(header.rect.left(), header.rect.bottom() + 2.0);
    let beside_name = pos2(
        header.rect.left() + full_width - HISTORY_RIGHT_MARGIN - arrows_size.x,
        header.rect.center().y - arrows_size.y / 2.0,
    );
    let arrows_at = below_header.lerp(beside_name, expansion);
    (action.back, action.forward) =
        history_buttons(ui, Rect::from_min_size(arrows_at, arrows_size), history);
    ui.add_space((arrows_size.y + 2.0) * (1.0 - expansion) + 4.0);

    for page in Page::ALL {
        let look = RowLook::Page {
            color: theme::color(ui, page.color_role()),
            selected: page == current,
        };
        let mut resp = row(ui, page.icon(), page.label(), look, expansion, full_width);
        if expansion < 0.5 {
            resp = resp.on_hover_text(page.label());
        }
        if resp.clicked() {
            action.page = Some(page);
        }
    }
    action
}

/// Small Back and Forward buttons side by side in `rect`. Returns which was clicked:
/// (back, forward).
fn history_buttons(ui: &mut egui::Ui, rect: Rect, history: HistoryButtons) -> (bool, bool) {
    let (back_rect, forward_rect) = rect.split_left_right_at_fraction(0.5);
    let back = history_button(
        ui,
        back_rect,
        Icon::Back,
        history.can_go_back,
        "Back (Alt+←, or the mouse's back button)",
    );
    let forward = history_button(
        ui,
        forward_rect,
        Icon::Forward,
        history.can_go_forward,
        "Forward (Alt+→, or the mouse's forward button)",
    );
    (back, forward)
}

/// One of the two history buttons, grayed out when there's nowhere to go. Returns whether it was clicked.
fn history_button(ui: &mut egui::Ui, rect: Rect, icon: Icon, enabled: bool, tip: &str) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, ui.scope_id().with(tip), sense);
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

/// How a sidebar row looks.
#[derive(Clone, Copy)]
enum RowLook {
    /// The "RelicView" row with the menu button.
    Header,
    /// A page, in its own color.
    Page {
        color: egui::Color32,
        selected: bool,
    },
}

/// One sidebar row, `width` wide: icon always, label when expanded. The whole row is the
/// button. A page's icon is in its color; the open page also gets a tinted background and
/// a bar in its color along the left edge.
fn row(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    look: RowLook,
    expansion: f32,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let painter = ui.painter_at(rect);
    let text_color = theme::color(ui, ColorRole::Text);
    let background = rect.shrink2(vec2(4.0, 2.0));
    let (icon_color, label_color, heading) = match look {
        RowLook::Header => (text_color, text_color, true),
        RowLook::Page { color, selected } => {
            if selected {
                painter.rect_filled(background, 6.0, color.gamma_multiply(0.20));
                let bar = Rect::from_min_size(
                    background.left_top() + vec2(0.0, 5.0),
                    vec2(3.0, background.height() - 10.0),
                );
                painter.rect_filled(bar, 2.0, color);
            }
            let label = if selected { color } else { text_color };
            (color, label, false)
        }
    };
    if resp.hovered() {
        painter.rect_filled(background, 6.0, text_color.gamma_multiply(0.07));
    }
    // Icon centered in the collapsed width, so it stays put while the panel animates.
    let icon_center = pos2(rect.left() + COLLAPSED_WIDTH / 2.0, rect.center().y);
    icons::paint(
        &painter,
        Rect::from_center_size(icon_center, vec2(ICON_SIZE, ICON_SIZE)),
        icon,
        icon_color,
    );
    if expansion > 0.3 {
        let alpha = ((expansion - 0.3) / 0.7).clamp(0.0, 1.0);
        let font = if heading {
            FontId::proportional(18.0)
        } else {
            FontId::proportional(15.0)
        };
        painter.text(
            pos2(rect.left() + COLLAPSED_WIDTH, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            label_color.gamma_multiply(alpha),
        );
    }
    resp
}
