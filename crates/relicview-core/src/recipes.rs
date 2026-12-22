//! Crafting recipes: what each blueprint costs to build, e.g. Volt Prime Neuroptics
//! Blueprint -> 150 Alloy Plate, 2 Neurodes, 1000 Polymer Bundle, 750 Circuits and
//! 15,000 credits.
//!
//! They come from Digital Extremes' official "Public Export" of game data (see
//! [`crate::api::PublicExportClient`]): `ExportRecipes` lists every recipe by internal
//! names ("/Lotus/Types/Recipes/WarframeRecipes/VoltPrimeHelmetBlueprint"), and the
//! other export files give those internal names their in-game names.
//!
//! Two other things from the export are kept with the recipes, since they're needed to
//! suggest where to farm the resources: which names are resources (with their
//! descriptions), and every mission's enemy levels (`ExportRegions`).

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::Result;
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::models::{EnemyLevels, PartRecipe, PrimeKind};

/// Bumped whenever what [`Recipes`] holds changes, so recipes saved by an older version
/// are downloaded again. 0 means saved before this was added.
pub const FORMAT: u32 = 1;

/// Recipes of the blueprints RelicView shows, by blueprint name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipes {
    /// [`FORMAT`] when they were saved.
    #[serde(default)]
    pub format: u32,
    /// When they were downloaded; they're refreshed after a week.
    pub fetched: Timestamp,
    /// Blueprint name, e.g. "Volt Prime Neuroptics Blueprint" -> its recipe.
    pub blueprints: BTreeMap<String, Recipe>,
    /// The resources DE's export lists, by name, with their in-game descriptions (empty
    /// if there's none). Only names RelicView might show are kept: the export has
    /// thousands. Empty in recipes saved before this was added.
    #[serde(default)]
    pub resources: BTreeMap<String, String>,
    /// Every star chart mission's enemy levels.
    #[serde(default)]
    pub node_levels: Vec<NodeLevels>,
    /// The Prime weapons that relics hold parts of, with their kind (from
    /// `ExportWeapons`).
    #[serde(default)]
    pub weapons: Vec<PrimeWeapon>,
}

/// A Prime weapon, e.g. Braton Prime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrimeWeapon {
    pub name: String,
    pub kind: PrimeKind,
    /// Internal name, e.g. "/Lotus/Weapons/Tenno/Rifle/BratonPrime".
    pub unique_name: String,
}

/// The enemy levels of one star chart mission, e.g. Ani on the Void: 20 to 25.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeLevels {
    /// As the drop data spells it ("Eris Mortem").
    pub planet: String,
    pub node: String,
    pub levels: EnemyLevels,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// Credits to start building it.
    pub credits: u64,
    pub ingredients: Vec<Ingredient>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ingredient {
    /// In-game name, e.g. "Neurodes" or (for a whole warframe) "Volt Prime Neuroptics".
    pub name: String,
    pub count: u64,
    /// It comes from relics itself, so it isn't a resource: a part ("Braton Prime
    /// Barrel", or "Volt Prime Neuroptics" from its relic blueprint), or another Prime
    /// (the two Bronco Primes in Akbronco Prime).
    #[serde(default)]
    pub from_relics: bool,
}

impl Recipes {
    /// Build the recipe list from the export files.
    ///
    /// - `recipes_json`: the `ExportRecipes` file.
    /// - `names`: internal name -> in-game name, from the other export files.
    /// - `relic_items`: every item relics hold. Only those blueprints are kept (all of
    ///   them would be over a megabyte), and it tells parts from resources.
    pub fn from_export(
        recipes_json: &str,
        names: &HashMap<String, String>,
        relic_items: &HashSet<String>,
        fetched: Timestamp,
    ) -> Result<Recipes> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct File {
            export_recipes: Vec<RawRecipe>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawRecipe {
            /// What the blueprint builds, e.g. ".../VoltPrimeHelmetComponent".
            result_type: String,
            #[serde(default)]
            build_price: u64,
            #[serde(default)]
            ingredients: Vec<RawIngredient>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct RawIngredient {
            item_type: String,
            item_count: u64,
        }

        let file: File = serde_json::from_str(&without_control_characters(recipes_json))?;
        let mut blueprints = BTreeMap::new();
        for raw in file.export_recipes {
            // A blueprint is named after what it builds: "Volt Prime Neuroptics" is built
            // from the "Volt Prime Neuroptics Blueprint".
            let Some(result) = names.get(&raw.result_type) else {
                continue;
            };
            let blueprint = format!("{result} Blueprint");
            if !relic_items.contains(&blueprint) || blueprints.contains_key(&blueprint) {
                continue;
            }
            let mut ingredients: Vec<Ingredient> = Vec::new();
            for raw_ingredient in raw.ingredients {
                let Some(name) = names.get(&raw_ingredient.item_type) else {
                    continue;
                };
                // Akbronco Prime lists "Bronco Prime" twice, once per pistol.
                if let Some(same) = ingredients.iter_mut().find(|i| &i.name == name) {
                    same.count += raw_ingredient.item_count;
                    continue;
                }
                let from_relics = relic_items.contains(name)
                    || relic_items.contains(&format!("{name} Blueprint"));
                ingredients.push(Ingredient {
                    name: name.clone(),
                    count: raw_ingredient.item_count,
                    from_relics,
                });
            }
            let recipe = Recipe {
                credits: raw.build_price,
                ingredients,
            };
            blueprints.insert(blueprint, recipe);
        }
        Ok(Recipes {
            format: FORMAT,
            fetched,
            blueprints,
            resources: BTreeMap::new(),
            node_levels: Vec::new(),
            weapons: Vec::new(),
        })
    }
}

impl Recipe {
    /// The ingredients that are resources: not parts or other Primes (see
    /// [`Ingredient::from_relics`]).
    pub fn resource_ingredients(&self) -> Vec<&Ingredient> {
        self.ingredients.iter().filter(|i| !i.from_relics).collect()
    }
}

/// Every part's recipe added up: the credits, and each resource's count, in the order
/// the resources first appear. `None` if there are no recipes.
pub fn add_up(part_recipes: &[&PartRecipe]) -> Option<PartRecipe> {
    if part_recipes.is_empty() {
        return None;
    }
    let mut total = PartRecipe {
        credits: 0,
        resources: Vec::new(),
        other_primes: Vec::new(),
    };
    for recipe in part_recipes {
        total.credits += recipe.credits;
        for need in &recipe.resources {
            match total.resources.iter_mut().find(|t| t.name == need.name) {
                Some(same) => same.count += need.count,
                None => total.resources.push(need.clone()),
            }
        }
        for prime in &recipe.other_primes {
            match total.other_primes.iter_mut().find(|t| t.name == prime.name) {
                Some(same) => same.count += prime.count,
                None => total.other_primes.push(prime.clone()),
            }
        }
    }
    Some(total)
}

/// One item of an export file such as `ExportResources`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportItem {
    /// Internal name, e.g. "/Lotus/Types/Items/MiscItems/Neurode".
    pub unique_name: String,
    /// In-game name, e.g. "Neurodes".
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// What kind of item it is in `ExportWeapons`, e.g. "LongGuns".
    #[serde(default)]
    pub product_category: Option<String>,
}

/// The Arsenal tab for a weapon of `ExportWeapons` category `category`: "LongGuns" are
/// primary weapons, "Pistols" secondary ones. `None` for the rest (arch-guns, sentinel
/// weapons, ...).
pub fn weapon_kind(category: &str) -> Option<PrimeKind> {
    match category {
        "LongGuns" => Some(PrimeKind::Primary),
        "Pistols" => Some(PrimeKind::Secondary),
        "Melee" => Some(PrimeKind::Melee),
        _ => None,
    }
}

/// The items of an export file, whose list is under `list_key` ("ExportResources").
pub fn items_from_export(json: &str, list_key: &str) -> Result<Vec<ExportItem>> {
    let mut items: Vec<ExportItem> = export_list(json, list_key)?;
    // Line breaks became spaces (see `without_control_characters`); tidy the gaps.
    for item in &mut items {
        if let Some(description) = &mut item.description {
            *description = description.split_whitespace().collect::<Vec<_>>().join(" ");
        }
    }
    Ok(items)
}

/// Every star chart mission's enemy levels, from `ExportRegions`.
pub fn node_levels_from_export(json: &str) -> Result<Vec<NodeLevels>> {
    /// One node of `ExportRegions` (it has more fields, which aren't needed).
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Region {
        name: String,
        /// The planet, e.g. "Void".
        system_name: String,
        min_enemy_level: u32,
        max_enemy_level: u32,
    }
    let regions: Vec<Region> = export_list(json, "ExportRegions")?;
    Ok(regions
        .into_iter()
        .map(|r| NodeLevels {
            planet: r.system_name,
            node: r.name,
            levels: EnemyLevels {
                min: r.min_enemy_level,
                max: r.max_enemy_level,
            },
        })
        .collect())
}

/// The list called `list_key` in an export file. Each file is an object with one list,
/// e.g. `{"ExportRegions": [...]}`.
fn export_list<T: DeserializeOwned>(json: &str, list_key: &str) -> Result<Vec<T>> {
    let mut file: HashMap<String, serde_json::Value> =
        serde_json::from_str(&without_control_characters(json))?;
    let list = file
        .remove(list_key)
        .ok_or_else(|| anyhow::anyhow!("export file has no `{list_key}` list"))?;
    Ok(serde_json::from_value(list)?)
}

/// The export files contain raw line breaks inside some text (item descriptions), which
/// JSON doesn't allow. Every control character becomes a space; outside text, spaces
/// are ordinary JSON whitespace, so nothing else changes.
fn without_control_characters(json: &str) -> String {
    json.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_recipes_with_in_game_names() {
        let recipes_json = "{\"ExportRecipes\": [
          {\"uniqueName\": \"/R/VoltPrimeHelmetBlueprint\", \"resultType\": \"/C/VoltPrimeHelmet\",
           \"buildPrice\": 15000, \"ingredients\": [
             {\"ItemType\": \"/M/Neurode\", \"ItemCount\": 2, \"ProductCategory\": \"MiscItems\"},
             {\"ItemType\": \"/M/Unknown\", \"ItemCount\": 9, \"ProductCategory\": \"MiscItems\"}]},
          {\"uniqueName\": \"/R/Other\", \"resultType\": \"/C/Other\", \"buildPrice\": 1,
           \"ingredients\": [], \"description\": \"line one\nline two\"}
        ]}";
        let names: HashMap<String, String> = [
            ("/C/VoltPrimeHelmet", "Volt Prime Neuroptics"),
            ("/C/Other", "Something Else"),
            ("/M/Neurode", "Neurodes"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .collect();
        let relic_items = HashSet::from(["Volt Prime Neuroptics Blueprint".to_owned()]);
        let recipes =
            Recipes::from_export(recipes_json, &names, &relic_items, Timestamp::UNIX_EPOCH)
                .unwrap();
        assert_eq!(
            recipes.blueprints.len(),
            1,
            "only wanted blueprints are kept"
        );
        let neuroptics = &recipes.blueprints["Volt Prime Neuroptics Blueprint"];
        assert_eq!(neuroptics.credits, 15000);
        assert_eq!(
            neuroptics.ingredients,
            [Ingredient {
                name: "Neurodes".into(),
                count: 2,
                from_relics: false,
            }],
            "unknown ingredients are left out"
        );
    }

    #[test]
    fn tells_parts_and_other_primes_from_resources() {
        // Akbronco Prime: two Bronco Primes (listed once per pistol), a Link part and
        // Orokin Cells.
        let recipes_json = r#"{"ExportRecipes": [
          {"uniqueName": "/R/AkbroncoPrimeBlueprint", "resultType": "/W/AkbroncoPrime",
           "buildPrice": 15000, "ingredients": [
             {"ItemType": "/W/BroncoPrime", "ItemCount": 1},
             {"ItemType": "/W/BroncoPrime", "ItemCount": 1},
             {"ItemType": "/P/AkbroncoPrimeLink", "ItemCount": 1},
             {"ItemType": "/M/OrokinCell", "ItemCount": 10}]}
        ]}"#;
        let names: HashMap<String, String> = [
            ("/W/AkbroncoPrime", "Akbronco Prime"),
            ("/W/BroncoPrime", "Bronco Prime"),
            ("/P/AkbroncoPrimeLink", "Akbronco Prime Link"),
            ("/M/OrokinCell", "Orokin Cell"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .collect();
        let relic_items: HashSet<String> = [
            "Akbronco Prime Blueprint",
            "Akbronco Prime Link",
            "Bronco Prime Blueprint",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let recipes =
            Recipes::from_export(recipes_json, &names, &relic_items, Timestamp::UNIX_EPOCH)
                .unwrap();
        let akbronco = &recipes.blueprints["Akbronco Prime Blueprint"];
        let ingredients: Vec<(&str, u64, bool)> = akbronco
            .ingredients
            .iter()
            .map(|i| (i.name.as_str(), i.count, i.from_relics))
            .collect();
        assert_eq!(
            ingredients,
            [
                ("Bronco Prime", 2, true),
                ("Akbronco Prime Link", 1, true),
                ("Orokin Cell", 10, false),
            ]
        );
        let resources: Vec<&str> = akbronco
            .resource_ingredients()
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(resources, ["Orokin Cell"]);
        assert_eq!(weapon_kind("Pistols"), Some(PrimeKind::Secondary));
        assert_eq!(weapon_kind("SpaceGuns"), None);
    }

    #[test]
    fn reads_items_from_an_export_file() {
        let json = "{\"ExportResources\": [{\"uniqueName\": \"/M/Neurode\", \"name\": \"Neurodes\",
                     \"description\": \"Line one.\r\n  Line two.\"}]}";
        let items = items_from_export(json, "ExportResources").unwrap();
        assert_eq!(items[0].unique_name, "/M/Neurode");
        assert_eq!(items[0].name, "Neurodes");
        assert_eq!(items[0].description.as_deref(), Some("Line one. Line two."));
    }

    #[test]
    fn adds_up_every_part() {
        let need = |name: &str, count| crate::models::ResourceNeed {
            name: name.into(),
            count,
            planets: Vec::new(),
            suggested: None,
            preferred: None,
            enemy: None,
        };
        let neuroptics = PartRecipe {
            credits: 15_000,
            resources: vec![need("Alloy Plate", 150), need("Neurodes", 2)],
            other_primes: Vec::new(),
        };
        let chassis = PartRecipe {
            credits: 15_000,
            resources: vec![need("Rubedo", 500), need("Alloy Plate", 200)],
            other_primes: Vec::new(),
        };
        let total = add_up(&[&neuroptics, &chassis]).unwrap();
        assert_eq!(total.credits, 30_000);
        let counts: Vec<(&str, u64)> = total
            .resources
            .iter()
            .map(|r| (r.name.as_str(), r.count))
            .collect();
        assert_eq!(
            counts,
            [("Alloy Plate", 350), ("Neurodes", 2), ("Rubedo", 500)]
        );
        assert!(add_up(&[]).is_none());
    }

    #[test]
    fn reads_node_levels_from_export_regions() {
        let json = r#"{"ExportRegions": [{"uniqueName": "SolNode405", "name": "Ani",
            "systemIndex": 13, "systemName": "Void", "nodeType": 0, "missionIndex": 2,
            "minEnemyLevel": 20, "maxEnemyLevel": 25}]}"#;
        let levels = node_levels_from_export(json).unwrap();
        assert_eq!(
            levels,
            [NodeLevels {
                planet: "Void".into(),
                node: "Ani".into(),
                levels: EnemyLevels { min: 20, max: 25 },
            }]
        );
    }
}
