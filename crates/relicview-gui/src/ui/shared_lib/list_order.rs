//! Sorting the Arsenal and relic lists: the "Sort" dropdown and the orders it offers.

use eframe::egui;
use relicview_core::ListOrder;

use super::theme::{self, ColorRole};

/// Where a Prime or relic comes from. Decides its color, and its place when sorting
/// by Source (see [`SourceGroup::position_when_sorting`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SourceGroup {
    /// Farmable from ordinary drop tables.
    Standard,
    /// Permanently unvaulted by Prime Legends.
    PrimeLegends,
    /// In Varzia's current Prime Resurgence rotation.
    PrimeResurgence,
    /// No current mission drops it (and it isn't in Prime Resurgence).
    Vaulted,
}

impl SourceGroup {
    /// When more than one applies, Prime Resurgence wins: it only lasts a few weeks, so
    /// it's the most useful thing to point out, and a vaulted item in it can be bought.
    pub fn of(in_resurgence: bool, prime_legends: bool, vaulted: bool) -> SourceGroup {
        if in_resurgence {
            SourceGroup::PrimeResurgence
        } else if prime_legends {
            SourceGroup::PrimeLegends
        } else if vaulted {
            SourceGroup::Vaulted
        } else {
            SourceGroup::Standard
        }
    }

    /// Where the group goes when sorting by Source: the highlighted groups at the top,
    /// then standard, then vaulted at the bottom.
    pub fn position_when_sorting(self) -> u8 {
        match self {
            SourceGroup::PrimeLegends => 0,
            SourceGroup::PrimeResurgence => 1,
            SourceGroup::Standard => 2,
            SourceGroup::Vaulted => 3,
        }
    }

    /// The color this group is shown in; `None` for the normal text color.
    pub fn highlight(self) -> Option<ColorRole> {
        match self {
            SourceGroup::Standard | SourceGroup::Vaulted => None,
            SourceGroup::PrimeLegends => Some(ColorRole::PrimeLegends),
            SourceGroup::PrimeResurgence => Some(ColorRole::Resurgence),
        }
    }

    /// How to draw an entry's name in a list: like [`Self::styled_name`], but a selected
    /// entry is left to the selection's own text color, which reads on its background.
    pub fn list_name(self, ui: &egui::Ui, name: &str, selected: bool) -> egui::RichText {
        if selected {
            egui::RichText::new(name).strong()
        } else {
            self.styled_name(ui, name)
        }
    }

    /// How to draw an entry's name in this group: its color, or grayed out if vaulted.
    pub fn styled_name(self, ui: &egui::Ui, name: &str) -> egui::RichText {
        let text = egui::RichText::new(name);
        match self.highlight() {
            Some(highlight) => text.color(theme::color(ui, highlight)),
            None if self == SourceGroup::Vaulted => text.weak(),
            None => text,
        }
    }
}

/// What a list entry is sorted by. Build one per entry and sort with
/// `sort_by_cached_key`, so each name is only broken into pieces once.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct SortKey {
    /// Compared first: [`SourceGroup::position_when_sorting`], or `None` when sorting by
    /// name only.
    group_position: Option<u8>,
    name: Vec<NamePiece>,
}

pub fn sort_key(order: ListOrder, name: &str, group: SourceGroup) -> SortKey {
    SortKey {
        group_position: match order {
            ListOrder::Name => None,
            ListOrder::Source => Some(group.position_when_sorting()),
        },
        name: natural_key(name),
    }
}

/// Alphabetical, ignoring case, but with runs of digits compared as numbers, so
/// "Lith A2" comes before "Lith A10".
#[cfg(test)]
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    natural_key(a).cmp(&natural_key(b))
}

/// A piece of a name: text and numbers are compared differently. (A number sorts
/// before text at the same position.)
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum NamePiece {
    Number(u64),
    Text(String),
}

/// "Lith A10 Relic" -> [Text("lith a"), Number(10), Text(" relic")].
fn natural_key(name: &str) -> Vec<NamePiece> {
    let mut pieces = Vec::new();
    let mut chars = name.chars().peekable();
    while let Some(&first) = chars.peek() {
        let is_digit = first.is_ascii_digit();
        let mut piece = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() != is_digit {
                break;
            }
            piece.push(c);
            chars.next();
        }
        pieces.push(if is_digit {
            // More digits than fit in a u64 can't happen in real names; treat as largest.
            NamePiece::Number(piece.parse().unwrap_or(u64::MAX))
        } else {
            NamePiece::Text(piece.to_lowercase())
        });
    }
    pieces
}

/// Draw "Sort [Name ▾]". `id` must differ between lists.
/// The "Sort" dropdown, as one row of a [`dropdown_grid`]: its label, then the
/// dropdown. `enabled` grays it out when the list it sorts isn't shown.
pub fn sort_row(ui: &mut egui::Ui, id: &str, order: &mut ListOrder, enabled: bool) {
    ui.add_enabled(enabled, egui::Label::new("Sort"));
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(("list_order", id))
            .selected_text(order.label())
            .show_ui(ui, |ui| {
                for choice in ListOrder::ALL {
                    ui.selectable_value(order, choice, choice.label());
                }
            })
            .response
            .on_hover_text(
                "Name: alphabetical.\nSource: Prime Legends, then Prime Resurgence, then \
                 standard, then vaulted, each alphabetical.",
            );
    });
    ui.end_row();
}

/// A list's dropdowns, one per row, with their labels in a column so the dropdowns line
/// up. `rows` adds the rows, e.g. with [`sort_row`].
pub fn dropdown_grid(ui: &mut egui::Ui, id: &str, rows: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(("list_dropdowns", id))
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, rows);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_sort_as_numbers() {
        let mut names = vec![
            "Lith A10 Relic",
            "Axi B1 Relic",
            "Lith A2 Relic",
            "lith a3 Relic",
        ];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            [
                "Axi B1 Relic",
                "Lith A2 Relic",
                "lith a3 Relic",
                "Lith A10 Relic"
            ]
        );
    }

    #[test]
    fn source_order_groups_then_names() {
        use SourceGroup::*;
        let mut entries = [
            ("Volt Prime", PrimeLegends),
            ("Hydroid Prime", PrimeResurgence),
            ("Zephyr Prime", Standard),
            ("Banshee Prime", Vaulted),
            ("Ash Prime", PrimeLegends),
            ("Atlas Prime", Standard),
        ];
        entries.sort_by_cached_key(|(name, group)| sort_key(ListOrder::Source, name, *group));
        let names: Vec<&str> = entries.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "Ash Prime",
                "Volt Prime",
                "Hydroid Prime",
                "Atlas Prime",
                "Zephyr Prime",
                "Banshee Prime"
            ]
        );
    }
}
