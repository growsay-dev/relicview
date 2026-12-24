//! Item pictures: warframe and weapon pictures, part icons and relic icons.
//!
//! The pictures belong to Digital Extremes. They aren't shipped with RelicView: the app
//! downloads each one the first time it's shown and keeps it in its data folder (see
//! [`crate::RelicService::image_png`]).
//!
//! Which picture belongs to which item comes from the warframestat.us `/warframes` and
//! `/items` lists ([`ItemImages`]). Weapon part icons ([`weapon_part_icon`]) and relic
//! icons ([`relic_icon`]) are fixed names instead. A new Prime's picture is often on the
//! image server before the lists name it, so a Prime the lists don't have yet gets the
//! usual name ([`usual_portrait_name`]).

use std::collections::BTreeMap;

use anyhow::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{MarketPrice, Refinement};

/// Bumped whenever what [`ItemImages`] holds changes, so a list saved by an older version
/// is downloaded again. 0 means saved before this was added (when only Primes were
/// kept), 1 before Market prices were added.
pub const FORMAT: u32 = 2;

/// Picture file names for every warframe and weapon, and every resource, e.g.
/// "VoltPrime.png". Also the Market prices, which come in the same download.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemImages {
    /// [`FORMAT`] when it was saved.
    #[serde(default)]
    pub format: u32,
    /// When the list was downloaded; it's refreshed after a week.
    pub fetched: Timestamp,
    /// Warframe name, e.g. "Volt Prime" -> its pictures.
    pub warframes: BTreeMap<String, WarframeImages>,
    /// Resource name, e.g. "Neurodes" -> its icon, "ComponentNeurode.png". Empty in
    /// lists saved before resource icons were added.
    #[serde(default)]
    pub resources: BTreeMap<String, String>,
    /// Weapon name, e.g. "Braton Prime" -> its picture, "BratonPrime.png". Empty in lists
    /// saved before weapons were added.
    #[serde(default)]
    pub weapons: BTreeMap<String, String>,
    /// Warframe or weapon name, e.g. "Volt" -> what it costs at the Market. Only the ones
    /// sold there.
    #[serde(default)]
    pub market_prices: BTreeMap<String, MarketPrice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarframeImages {
    /// The warframe itself, e.g. "VoltPrime.png".
    pub portrait: String,
    /// Component name as the list has it ("Blueprint", "Neuroptics", "Chassis",
    /// "Systems") -> its icon, e.g. "GenericWarframePrimeHelmet.png".
    pub parts: BTreeMap<String, String>,
}

impl ItemImages {
    /// Picture of a warframe or weapon, e.g. "Volt Prime" -> "VoltPrime.png". A Prime
    /// the lists don't have yet gets the usual name, which may not exist.
    pub fn portrait(&self, prime: &str) -> Option<String> {
        let listed = match self.warframes.get(prime) {
            Some(images) => Some(&images.portrait),
            None => self.weapons.get(prime),
        };
        listed.cloned().or_else(|| usual_portrait_name(prime))
    }

    /// Icon of a warframe's or weapon's part. `part` is RelicView's part label, e.g.
    /// "Blueprint", "Neuroptics Blueprint" or "Barrel" (see [`crate::plan::part_label`]).
    ///
    /// Prime part icons are generic (every Prime's Neuroptics share one icon), so for a
    /// warframe the list doesn't have yet (new ones take a while to appear), this falls
    /// back to the icon most warframes use for that part. A non-Prime weapon's parts
    /// drop as blueprints, so they get the blueprint icon.
    pub fn part_icon(&self, prime: &str, part: &str) -> Option<&str> {
        if let Some(images) = self.warframes.get(prime) {
            // "Neuroptics Blueprint" is the "Neuroptics" component; "Blueprint" is itself.
            let component = part.split_whitespace().next()?;
            return images.parts.get(component).map(String::as_str);
        }
        if !prime.ends_with(" Prime") {
            return part.ends_with("Blueprint").then_some(BLUEPRINT_ICON);
        }
        if let Some(icon) = weapon_part_icon(part) {
            return Some(icon);
        }
        self.most_common_part_icon(part.split_whitespace().next()?)
    }

    fn most_common_part_icon(&self, component: &str) -> Option<&str> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for images in self.warframes.values() {
            if let Some(icon) = images.parts.get(component) {
                *counts.entry(icon).or_default() += 1;
            }
        }
        counts
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .map(|(icon, _)| icon)
    }

    /// Icon of a resource, e.g. "Neurodes".
    pub fn resource_icon(&self, resource: &str) -> Option<&str> {
        self.resources.get(resource).map(String::as_str)
    }

    /// Add the resource icons, weapon pictures and Market prices from the warframestat.us
    /// `/items` list (name, category, picture name and Market prices of every item).
    /// Resources are in the "Resources" and "Misc" categories, weapons in "Primary",
    /// "Secondary" and "Melee", warframes in "Warframes".
    pub fn add_items(&mut self, items_json: &str) -> Result<()> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawItem {
            name: String,
            #[serde(default)]
            category: String,
            image_name: Option<String>,
            /// The built item's Market price, in platinum.
            market_cost: Option<u32>,
            /// The blueprint's Market price, in credits.
            bp_cost: Option<u32>,
        }
        let items: Vec<RawItem> = serde_json::from_str(items_json)?;
        self.resources.clear();
        self.weapons.clear();
        self.market_prices.clear();
        for item in items {
            let sold_at_market = item.market_cost.is_some() || item.bp_cost.is_some();
            let is_gear = matches!(
                item.category.as_str(),
                "Warframes" | "Primary" | "Secondary" | "Melee"
            );
            // Some names are listed twice (e.g. a warframe and its Codex entry), and only
            // one copy has the prices: keep the first that does.
            if sold_at_market && is_gear {
                self.market_prices
                    .entry(item.name.clone())
                    .or_insert(MarketPrice {
                        platinum: item.market_cost,
                        blueprint_credits: item.bp_cost,
                    });
            }
            let Some(image) = item.image_name.filter(|n| is_safe_image_name(n)) else {
                continue;
            };
            match item.category.as_str() {
                "Resources" | "Misc" => {
                    self.resources.insert(item.name, image);
                }
                "Primary" | "Secondary" | "Melee" => {
                    self.weapons.insert(item.name, image);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Read the warframestat.us `/warframes` list, keeping only picture names that are
    /// safe to use as file names.
    pub fn parse(json: &str, fetched: Timestamp) -> Result<ItemImages> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawWarframe {
            name: String,
            image_name: Option<String>,
            #[serde(default)]
            components: Vec<RawComponent>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawComponent {
            name: String,
            image_name: Option<String>,
        }

        let raw: Vec<RawWarframe> = serde_json::from_str(json)?;
        let warframes = raw
            .into_iter()
            .filter_map(|w| {
                let portrait = w.image_name.filter(|n| is_safe_image_name(n))?;
                let parts = w
                    .components
                    .into_iter()
                    .filter_map(|c| Some((c.name, c.image_name.filter(|n| is_safe_image_name(n))?)))
                    .collect();
                Some((w.name, WarframeImages { portrait, parts }))
            })
            .collect();
        Ok(ItemImages {
            format: FORMAT,
            fetched,
            warframes,
            resources: BTreeMap::new(),
            weapons: BTreeMap::new(),
            market_prices: BTreeMap::new(),
        })
    }
}

/// The name most Prime pictures follow: the item's name without spaces or punctuation,
/// e.g. "Kullervo Prime" -> "KullervoPrime.png". Only for names ending in " Prime".
pub fn usual_portrait_name(prime: &str) -> Option<String> {
    if !prime.ends_with(" Prime") {
        return None;
    }
    let letters: String = prime
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let name = format!("{letters}.png");
    is_safe_image_name(&name).then_some(name)
}

/// The icon every blueprint has.
const BLUEPRINT_ICON: &str = "blueprint.png";

/// Icon of a Prime weapon part, e.g. "Barrel" -> "GenericGunPrimeBarrel.png". Every Prime
/// weapon's parts use DE's generic icons, so they're fixed here; the lists that name them
/// per weapon are several megabytes.
pub fn weapon_part_icon(part: &str) -> Option<&'static str> {
    let icon = match part {
        "Blueprint" => BLUEPRINT_ICON,
        "Barrel" => "GenericGunPrimeBarrel.png",
        "Receiver" => "GenericGunPrimeReceiver.png",
        "Stock" | "String" | "Chain" => "GenericGunPrimeStock.png",
        "Blade" | "Blades" | "Disc" | "Head" | "Upper Limb" | "Lower Limb" | "Stars" => {
            "GenericWeaponPrimeBlade.png"
        }
        "Handle" | "Hilt" | "Gauntlet" => "GenericWeaponPrimeHilt.png",
        "Guard" | "Boot" => "GenericWeaponPrimeGuard.png",
        "Grip" | "Pouch" => "GenericComponentPrimeLatch.png",
        "Link" | "Ornament" => "GenericComponentPrimePlug.png",
        _ => return None,
    };
    Some(icon)
}

/// Icon of a relic at a refinement, e.g. Axi at Radiant -> "RelicAxiC.png". `None` for
/// tiers without a known icon.
///
/// The pattern comes from the item list: "Relic" + tier + a letter for the refinement
/// (Intact D, Exceptional A, Flawless B, Radiant C). Requiem relics are "Immortal".
pub fn relic_icon(tier: &str, refinement: Refinement) -> Option<String> {
    let tier_in_file_name = match tier {
        "Lith" | "Meso" | "Neo" | "Axi" => tier,
        "Requiem" => "Immortal",
        _ => return None,
    };
    let refinement_letter = match refinement {
        Refinement::Intact => 'D',
        Refinement::Exceptional => 'A',
        Refinement::Flawless => 'B',
        Refinement::Radiant => 'C',
    };
    Some(format!("Relic{tier_in_file_name}{refinement_letter}.png"))
}

/// Picture names come from the web and become file names in the data folder, so only
/// plain names are allowed: letters, digits, '-', '_' and '.', ending in ".png", and no
/// "..". That rules out paths like "../x.png" or "C:\x.png".
pub fn is_safe_image_name(name: &str) -> bool {
    let plain_characters = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    plain_characters
        && name.len() <= 100
        && name.ends_with(".png")
        && !name.starts_with('.')
        && !name.contains("..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_warframes_and_their_parts() {
        let json = r#"[
          {"name": "Volt", "imageName": "Volt.png", "components": []},
          {"name": "Volt Prime", "imageName": "VoltPrime.png", "components": [
            {"name": "Blueprint", "imageName": "blueprint.png"},
            {"name": "Neuroptics", "imageName": "GenericWarframePrimeHelmet.png"},
            {"name": "Systems", "imageName": "../../evil.png"}
          ]}
        ]"#;
        let images = ItemImages::parse(json, Timestamp::UNIX_EPOCH).unwrap();
        assert_eq!(images.portrait("Volt").as_deref(), Some("Volt.png"));
        assert_eq!(
            images.portrait("Volt Prime").as_deref(),
            Some("VoltPrime.png")
        );
        assert_eq!(
            images.part_icon("Volt Prime", "Blueprint"),
            Some("blueprint.png")
        );
        assert_eq!(
            images.part_icon("Volt Prime", "Neuroptics Blueprint"),
            Some("GenericWarframePrimeHelmet.png")
        );
        assert_eq!(
            images.part_icon("Volt Prime", "Systems Blueprint"),
            None,
            "unsafe names are dropped"
        );
        assert_eq!(
            images.part_icon("Kullervo Prime", "Neuroptics Blueprint"),
            Some("GenericWarframePrimeHelmet.png"),
            "a Prime missing from the list gets the usual icon"
        );
        assert_eq!(
            images.portrait("Kullervo Prime").as_deref(),
            Some("KullervoPrime.png"),
            "a Prime missing from the list gets the usual name"
        );
    }

    #[test]
    fn reads_resource_icons_and_weapon_pictures() {
        let mut images = ItemImages::parse("[]", Timestamp::UNIX_EPOCH).unwrap();
        let items = r#"[
          {"name": "Neurodes", "category": "Misc", "imageName": "ComponentNeurode.png"},
          {"name": "Volt Prime", "category": "Warframes", "imageName": "VoltPrime.png"},
          {"name": "Rubedo", "category": "Resources", "imageName": "../bad.png"},
          {"name": "Braton Prime", "category": "Primary", "imageName": "BratonPrime.png"},
          {"name": "Braton", "category": "Primary", "imageName": "Braton.png"},
          {"name": "Volt", "category": "Warframes"},
          {"name": "Volt", "category": "Warframes", "marketCost": 75, "bpCost": 35000},
          {"name": "Atlas", "category": "Warframes", "marketCost": 275}
        ]"#;
        images.add_items(items).unwrap();
        assert_eq!(
            images.market_prices.get("Volt"),
            Some(&MarketPrice {
                platinum: Some(75),
                blueprint_credits: Some(35000)
            })
        );
        assert_eq!(images.market_prices["Atlas"].blueprint_credits, None);
        assert!(!images.market_prices.contains_key("Braton"));
        assert_eq!(
            images.portrait("Braton Prime").as_deref(),
            Some("BratonPrime.png")
        );
        assert_eq!(images.portrait("Braton").as_deref(), Some("Braton.png"));
        assert_eq!(
            images.part_icon("Braton", "Barrel Blueprint"),
            Some("blueprint.png"),
            "a non-Prime's parts drop as blueprints"
        );
        assert_eq!(
            images.part_icon("Dual Kamas", "Blade"),
            None,
            "no Prime icons"
        );
        assert_eq!(
            images.part_icon("Braton Prime", "Barrel"),
            Some("GenericGunPrimeBarrel.png")
        );
        assert_eq!(
            images.part_icon("Dakra Prime", "Handle"),
            Some("GenericWeaponPrimeHilt.png")
        );
        assert_eq!(
            images.resource_icon("Neurodes"),
            Some("ComponentNeurode.png")
        );
        assert_eq!(images.resource_icon("Volt Prime"), None, "not a resource");
        assert_eq!(
            images.resource_icon("Rubedo"),
            None,
            "unsafe names are dropped"
        );
    }

    #[test]
    fn relic_icons_follow_the_pattern() {
        assert_eq!(
            relic_icon("Axi", Refinement::Radiant).as_deref(),
            Some("RelicAxiC.png")
        );
        assert_eq!(
            relic_icon("Lith", Refinement::Intact).as_deref(),
            Some("RelicLithD.png")
        );
        assert_eq!(
            relic_icon("Requiem", Refinement::Flawless).as_deref(),
            Some("RelicImmortalB.png")
        );
        assert_eq!(relic_icon("Vanguard", Refinement::Intact), None);
    }

    #[test]
    fn only_plain_file_names_are_safe() {
        for good in ["VoltPrime.png", "blueprint.png", "Generic-Part_2.png"] {
            assert!(is_safe_image_name(good), "{good}");
        }
        for bad in [
            "../x.png",
            "a/b.png",
            "C:\\x.png",
            "x.png.exe",
            ".hidden.png",
            "x..png",
            "",
            "x.jpg",
        ] {
            assert!(!is_safe_image_name(bad), "{bad}");
        }
    }
}
