//! Relic item rarity (Common / Uncommon / Rare), worked out from the drop chances.
//!
//! The drop data's own `rarity` labels for relic contents can't be trusted: every
//! Common item is labelled "Uncommon", and at Radiant the Rare item is labelled
//! "Uncommon" too. It looks like the source picks the label from the chance at each
//! refinement, not from the item's slot in the relic.
//!
//! An item's rarity is its slot in the relic and is the same at every refinement. A
//! standard relic has three tiers of Intact chance (3 items at 25.33%, 2 at 11%, 1 at
//! 2%): the most likely tier is Common, the next Uncommon, the least likely Rare. That's
//! what this module uses, so it keeps working if the exact percentages change. Relics
//! that don't have exactly three tiers (e.g. Requiem relics) keep the source's labels.

use std::collections::HashMap;

const RARITIES_MOST_LIKELY_FIRST: [&str; 3] = ["Common", "Uncommon", "Rare"];

/// Rarity of each item in one relic, given each item's chance when opened Intact.
///
/// Returns `None` when the relic doesn't have exactly three tiers of chance, so the
/// caller should keep the labels from the data.
pub fn rarities_from_intact_chances<'a>(
    intact_chances: impl IntoIterator<Item = (&'a str, f64)>,
) -> Option<HashMap<&'a str, &'static str>> {
    let intact_chances: Vec<(&str, f64)> = intact_chances.into_iter().collect();

    let mut tiers: Vec<f64> = intact_chances.iter().map(|(_, chance)| *chance).collect();
    tiers.sort_by(|a, b| b.total_cmp(a)); // most likely first
    tiers.dedup_by(|a, b| same_chance(*a, *b));
    if tiers.len() != RARITIES_MOST_LIKELY_FIRST.len() {
        return None;
    }

    let rarity_of = |chance: f64| {
        let tier = tiers.iter().position(|t| same_chance(*t, chance))?;
        Some(RARITIES_MOST_LIKELY_FIRST[tier])
    };
    intact_chances
        .iter()
        .map(|(item, chance)| Some((*item, rarity_of(*chance)?)))
        .collect()
}

/// Chances are percentages with two decimals; compare them with a small tolerance.
fn same_chance(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.001
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_relic_gets_three_commons_two_uncommons_one_rare() {
        let neo_a17 = [
            ("Afentis Prime Blueprint", 2.0),
            ("Alternox Prime Barrel", 11.0),
            ("2X Forma Blueprint", 11.0),
            ("Kullervo Prime Blueprint", 25.33),
            ("Sarofang Prime Handle", 25.33),
            ("Daikyu Prime String", 25.33),
        ];
        let rarities = rarities_from_intact_chances(neo_a17).unwrap();
        assert_eq!(rarities["Kullervo Prime Blueprint"], "Common");
        assert_eq!(rarities["Daikyu Prime String"], "Common");
        assert_eq!(rarities["2X Forma Blueprint"], "Uncommon");
        assert_eq!(rarities["Afentis Prime Blueprint"], "Rare");
    }

    #[test]
    fn unusual_relic_keeps_the_data_labels() {
        let requiem = [("Lohk", 9.5), ("Xata", 9.5), ("Jahu", 9.5)];
        assert_eq!(rarities_from_intact_chances(requiem), None);
    }
}
