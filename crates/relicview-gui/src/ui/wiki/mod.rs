//! Wiki page: reference information, split into sub-tabs along the top, like the
//! Arsenal page.
//!
//! Each sub-tab is its own module. To add one: add a variant to [`WikiTab`] (and to its
//! `ALL` list, with a label), add its page as a field of [`WikiPage`], and show it in
//! [`WikiPage::show`].

pub mod resources;
pub mod rotations;

use std::collections::BTreeSet;

use eframe::egui;

use super::nav::Nav;
use super::tabs::{self, Tab};
use super::tasks::Tasks;
use resources::ResourcesPage;
use rotations::RotationsPage;

/// The sub-tabs of the Wiki page, in the order they're shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WikiTab {
    /// What each mission type's rotations A, B and C take.
    #[default]
    Rotations,
    /// Crafting resources: where they drop and what needs them.
    Resources,
}

impl Tab for WikiTab {
    const ALL: &'static [WikiTab] = &[WikiTab::Rotations, WikiTab::Resources];

    fn label(self) -> &'static str {
        match self {
            WikiTab::Rotations => "Mission rotations",
            WikiTab::Resources => "Resources",
        }
    }
}

#[derive(Default)]
pub struct WikiPage {
    /// The sub-tab currently shown.
    pub current_tab: WikiTab,
    pub rotations: RotationsPage,
    pub resources: ResourcesPage,
}

impl WikiPage {
    /// Draw the sub-tab bar and the current sub-tab. Returns a link the user clicked, if
    /// it points to another page. `preferred` = the user's preferred mission types.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        tasks: &Tasks,
        preferred: &BTreeSet<String>,
    ) -> Option<Nav> {
        tabs::tab_bar(ui, "wiki_tabs", &mut self.current_tab);
        match self.current_tab {
            WikiTab::Rotations => {
                self.rotations.show(ui, preferred);
                None
            }
            WikiTab::Resources => self.resources.show(ui, tasks),
        }
    }
}
