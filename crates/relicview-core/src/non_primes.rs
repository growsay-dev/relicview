//! Non-Prime warframes and weapons (and the few Primes that never came from relics):
//! their parts, and where in the drop tables each part drops.
//!
//! Which warframes and weapons there are, and what each one's blueprint takes, come from
//! DE's Public Export (kept with the recipes, see [`crate::recipes::non_primes`]). Where a
//! part drops comes from the drop tables: star chart mission rewards, bounties, enemies'
//! blueprint drops, key and special missions, and the Sortie. Many non-Primes come from
//! places the drop tables don't cover (the Market, quests, the Clan Dojo, vendors), so
//! they have no drops.

use std::collections::HashSet;

use crate::models::{DropSource, PartDrop, PartPlan};
use crate::plan::{part_order_key, rotation_rank};
use crate::recipes::{Recipes, non_prime_parts};

/// One row of the drop tables that may be a part, e.g. "Ash Systems Blueprint" from a
/// Grineer Galleon assassination at 22.56%.
pub struct DropRow {
    /// As the drop tables spell it (they capitalize some names differently from the
    /// export: "Ekwana Ii Jai" for "Ekwana II Jai").
    pub item: String,
    pub source: DropSource,
    /// Percent chance per reward, or per kill for an enemy.
    pub chance: f64,
}

/// A part of a non-Prime, e.g. Ash's Neuroptics.
#[derive(Debug, Clone, PartialEq)]
pub struct NonPrimePart {
    /// What the drop tables would call it, e.g. "Ash Neuroptics Blueprint". The
    /// non-Prime's own blueprint is "Ash Blueprint".
    pub item: String,
    /// The item without the non-Prime's name, e.g. "Neuroptics Blueprint".
    pub label: String,
    /// How many of it the non-Prime takes.
    pub needed: u64,
}

/// The parts of the non-Prime `name`, its own blueprint first, from its recipe. Empty if
/// the export has no recipe for it (Kuva Lich weapons come from Liches, not
/// blueprints).
pub fn parts(name: &str, recipes: &Recipes) -> Vec<NonPrimePart> {
    let main_blueprint = format!("{name} Blueprint");
    let Some(main_recipe) = recipes.blueprints.get(&main_blueprint) else {
        return Vec::new();
    };
    let mut parts = vec![NonPrimePart {
        item: main_blueprint,
        label: "Blueprint".to_owned(),
        needed: 1,
    }];
    for ingredient in non_prime_parts(name, main_recipe) {
        // A part with a recipe drops as its blueprint; one without drops as itself.
        let blueprint = format!("{} Blueprint", ingredient.name);
        let item = if recipes.blueprints.contains_key(&blueprint) {
            blueprint
        } else {
            ingredient.name.clone()
        };
        let label = item[name.len()..].trim_start().to_owned();
        parts.push(NonPrimePart {
            item,
            label,
            needed: ingredient.count,
        });
    }
    parts[1..].sort_by(|a, b| part_order_key(&a.label).cmp(&part_order_key(&b.label)));
    parts
}

/// Every name the drop tables may list `part` under, lowercased: its blueprint, or the
/// built part itself ("ash neuroptics blueprint" and "ash neuroptics").
pub fn drop_names(part: &NonPrimePart) -> Vec<String> {
    let item = part.item.to_lowercase();
    match item.strip_suffix(" blueprint") {
        // The non-Prime's own blueprint never drops as the finished item.
        Some(built) if part.label != "Blueprint" => vec![built.to_owned(), item],
        _ => vec![item],
    }
}

/// Whether any of `parts` is in the drop tables, whose items (lowercased) are `dropped`.
pub fn has_drops(parts: &[NonPrimePart], dropped: &HashSet<String>) -> bool {
    parts
        .iter()
        .flat_map(drop_names)
        .any(|name| dropped.contains(&name))
}

/// The places in `rows` that give `part`, most likely first. `rows` may hold other
/// items' rows too. A place listed more than once (a key mission's tiers) keeps its
/// most likely row.
pub fn part_drops(part: &NonPrimePart, rows: &[DropRow]) -> Vec<PartDrop> {
    let names = drop_names(part);
    let mut drops: Vec<PartDrop> = rows
        .iter()
        .filter(|row| names.contains(&row.item.to_lowercase()))
        .map(|row| PartDrop {
            source: row.source.clone(),
            chance: row.chance,
        })
        .collect();
    // Most likely first; on a tie, the earlier rotation, which comes sooner.
    drops.sort_by(|a, b| {
        b.chance.total_cmp(&a.chance).then_with(|| {
            rotation_rank(a.source.rotation()).cmp(&rotation_rank(b.source.rotation()))
        })
    });
    let mut unique: Vec<PartDrop> = Vec::new();
    for drop in drops {
        if !unique.iter().any(|kept| kept.source == drop.source) {
            unique.push(drop);
        }
    }
    unique
}

/// `part` as a plan's part: where it drops, the most likely place, and the most likely
/// among missions of the preferred mission types (`preferred_types` says whether a
/// mission type is one). The service adds the recipe.
pub fn plan_part(
    part: &NonPrimePart,
    rows: &[DropRow],
    preferred_types: &dyn Fn(&str) -> bool,
) -> PartPlan {
    let drops = part_drops(part, rows);
    let preferred_drop = drops
        .iter()
        .find(|d| d.source.game_mode().is_some_and(preferred_types))
        .cloned();
    PartPlan {
        item: part.item.clone(),
        part: part.label.clone(),
        needed: part.needed,
        relics: Vec::new(),
        ideal: None,
        preferred: None,
        best_drop: drops.first().cloned(),
        preferred_drop,
        drops,
        recipe: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipes::{Ingredient, Recipe};

    fn recipe(ingredients: &[(&str, u64, bool)]) -> Recipe {
        Recipe {
            credits: 15000,
            ingredients: ingredients
                .iter()
                .map(|&(name, count, not_a_resource)| Ingredient {
                    name: name.to_owned(),
                    count,
                    not_a_resource,
                })
                .collect(),
        }
    }

    fn recipes(blueprints: Vec<(&str, Recipe)>) -> Recipes {
        let mut recipes = Recipes::from_export(
            "{\"ExportRecipes\": []}",
            &Default::default(),
            &HashSet::new(),
            &[],
            jiff::Timestamp::UNIX_EPOCH,
        )
        .unwrap();
        recipes.blueprints = blueprints
            .into_iter()
            .map(|(name, recipe)| (name.to_owned(), recipe))
            .collect();
        recipes
    }

    fn mission(node: &str, game_mode: &str, rotation: Option<&str>) -> DropSource {
        DropSource::Mission {
            planet: "Mercury".into(),
            node: node.into(),
            game_mode: game_mode.into(),
            rotation: rotation.map(str::to_owned),
        }
    }

    fn row(item: &str, source: DropSource, chance: f64) -> DropRow {
        DropRow {
            item: item.to_owned(),
            source,
            chance,
        }
    }

    #[test]
    fn parts_come_from_the_main_blueprint() {
        let recipes = recipes(vec![
            (
                "Ash Blueprint",
                recipe(&[
                    ("Ash Systems", 1, true),
                    ("Ash Neuroptics", 1, true),
                    ("Orokin Cell", 1, false),
                ]),
            ),
            ("Ash Neuroptics Blueprint", recipe(&[])),
            ("Ash Systems Blueprint", recipe(&[])),
        ]);
        let labels: Vec<String> = parts("Ash", &recipes)
            .into_iter()
            .map(|p| p.label)
            .collect();
        assert_eq!(
            labels,
            ["Blueprint", "Neuroptics Blueprint", "Systems Blueprint"]
        );
        assert!(
            parts("Kuva Bramma", &recipes).is_empty(),
            "no recipe, no parts"
        );
    }

    #[test]
    fn a_part_without_a_recipe_drops_as_itself() {
        let recipes = recipes(vec![(
            "Dual Kamas Blueprint",
            recipe(&[("Dual Kamas Blade", 2, true)]),
        )]);
        let blade = &parts("Dual Kamas", &recipes)[1];
        assert_eq!(
            (blade.item.as_str(), blade.label.as_str(), blade.needed),
            ("Dual Kamas Blade", "Blade", 2)
        );
    }

    #[test]
    fn drops_are_ranked_and_matched_whatever_the_capitals() {
        let part = NonPrimePart {
            item: "Ekwana II Jai Blueprint".into(),
            label: "Jai Blueprint".into(),
            needed: 1,
        };
        let key = DropSource::Key {
            key: "Some Key".into(),
            rotation: Some("A".into()),
        };
        let rows = [
            row(
                "Ekwana Ii Jai Blueprint",
                mission("Apollodorus", "Survival", Some("C")),
                5.0,
            ),
            row(
                "Ekwana Ii Jai Blueprint",
                mission("Tolstoj", "Assassination", None),
                22.56,
            ),
            row("Ekwana Ii Jai Blueprint", key.clone(), 2.0),
            // The same key's other tier.
            row("Ekwana Ii Jai Blueprint", key.clone(), 4.0),
            row("Forma Blueprint", mission("Lares", "Defense", None), 50.0),
        ];
        let survival = |game_mode: &str| game_mode == "Survival";
        let plan = plan_part(&part, &rows, &survival);
        let chances: Vec<f64> = plan.drops.iter().map(|d| d.chance).collect();
        assert_eq!(
            chances,
            [22.56, 5.0, 4.0],
            "one row per place, most likely first"
        );
        assert_eq!(plan.best_drop.map(|d| d.chance), Some(22.56));
        assert_eq!(plan.preferred_drop.map(|d| d.chance), Some(5.0));
    }

    #[test]
    fn has_drops_checks_every_part() {
        let parts = [
            NonPrimePart {
                item: "Ash Blueprint".into(),
                label: "Blueprint".into(),
                needed: 1,
            },
            NonPrimePart {
                item: "Ash Systems Blueprint".into(),
                label: "Systems Blueprint".into(),
                needed: 1,
            },
        ];
        let dropped = HashSet::from(["ash systems blueprint".to_owned()]);
        assert!(has_drops(&parts, &dropped));
        assert!(!has_drops(&parts[..1], &dropped));
    }
}
