//! Arsenal page: the player's gear, split into sub-tabs along the top.
//!
//! Each sub-tab is its own module (just `warframes` for now). To add one, e.g. weapons:
//! add a variant to [`ArsenalTab`], give it a label, add its page as a field of
//! [`ArsenalPage`], and show it in [`ArsenalPage::show`].

pub mod warframes;

use eframe::egui;
use relicview_core::ChanceSettings;

use super::nav::Nav;
use super::tasks::Tasks;
use warframes::WarframesPage;

/// The sub-tabs of the Arsenal page, in the order they're shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ArsenalTab {
    /// Prime warframes and the relics for their parts.
    #[default]
    Warframes,
}

impl ArsenalTab {
    pub const ALL: [ArsenalTab; 1] = [ArsenalTab::Warframes];

    pub fn label(self) -> &'static str {
        match self {
            ArsenalTab::Warframes => "Warframes",
        }
    }
}

pub struct ArsenalPage {
    /// The sub-tab currently shown.
    pub current_tab: ArsenalTab,
    pub warframes: WarframesPage,
}

impl ArsenalPage {
    /// `pending_warframe` is selected once the warframe list has loaded (from `--warframe`).
    pub fn new(pending_warframe: Option<String>) -> Self {
        Self {
            current_tab: ArsenalTab::default(),
            warframes: WarframesPage::with_pending(pending_warframe),
        }
    }

    /// Draw the sub-tab bar and the current sub-tab. Returns a link the user clicked, if
    /// it points to another page. `chances` are the chance-settings preferences.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        chances: &mut ChanceSettings,
    ) -> Option<Nav> {
        let tab_bar_frame =
            egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 5));
        egui::Panel::top("arsenal_tabs")
            .frame(tab_bar_frame)
            .show(ui, |ui| self.show_tab_bar(ui));

        match self.current_tab {
            ArsenalTab::Warframes => self.warframes.show(ui, tasks, chances),
        }
    }

    fn show_tab_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for tab in ArsenalTab::ALL {
                ui.selectable_value(&mut self.current_tab, tab, tab.label());
            }
        });
    }
}
