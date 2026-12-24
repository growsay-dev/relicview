//! The bar of sub-tabs along the top of a page (Arsenal, Wiki).

use eframe::egui;

use super::shared_lib::theme;

/// A page's sub-tabs: an enum with every tab in order, each with a label.
pub trait Tab: Copy + PartialEq + 'static {
    /// Every tab, in the order they're shown.
    const ALL: &'static [Self];
    fn label(self) -> &'static str;
}

/// Draw the tab bar at the top of the page, switching `current` when a tab is clicked.
/// `id` must be unique per page, e.g. "wiki_tabs".
pub fn tab_bar<T: Tab>(ui: &mut egui::Ui, id: &str, current: &mut T) {
    let frame = theme::bar_frame(ui, egui::Margin::symmetric(10, 6));
    egui::Panel::top(id.to_owned()).frame(frame).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(12.0, 4.0);
            for &tab in T::ALL {
                ui.selectable_value(current, tab, tab.label());
            }
        });
    });
}
