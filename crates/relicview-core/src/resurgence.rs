//! Prime Resurgence: Varzia's rotating stock of vaulted Primes at Maroo's Bazaar.
//!
//! Source: warframestat.us `vaultTrader` (live game state). Warframes are recognized by
//! their internal path (`/Powersuits/`), weapons by matching their internal path to DE's
//! export (see [`crate::recipes::PrimeWeapon`]), and past rotations by the "M P V <names>
//! Prime ... Pack" schedule entries.
//!
//! Varzia's relics are ordinary relics under special internal names, e.g.
//! `T4VoidProjectionSevagothHydroidVaultABronze` is Axi B10 (Intact). The trader data only
//! has those internal names, so [`Resurgence::resolve_relics`] looks them up in the
//! warframestat.us item database to get the real relic names.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resurgence {
    pub activation: Timestamp,
    pub expiry: Timestamp,
    /// Where Varzia is, e.g. "Maroo's Bazaar (Mars)".
    pub location: String,
    /// Featured Prime warframes, e.g. "Sevagoth Prime".
    pub warframes: Vec<String>,
    /// Featured Prime weapons, e.g. "Ballistica Prime". Empty in rotations saved before
    /// weapons were added.
    #[serde(default)]
    pub weapons: Vec<String>,
    /// Real names of the relics sold for Aya, e.g. "Axi B10 Relic". Empty until
    /// [`Resurgence::resolve_relics`] has run.
    pub relics: Vec<String>,
    /// Internal names of the relics sold, without refinement, e.g.
    /// "T4VoidProjectionSevagothHydroidVaultA".
    pub relic_ids: Vec<String>,
    /// For each warframe seen in an earlier rotation: when its latest one ended.
    pub last_seen: BTreeMap<String, Timestamp>,
}

impl Resurgence {
    pub fn is_active(&self, now: Timestamp) -> bool {
        self.activation <= now && now < self.expiry
    }

    /// Whether a Prime warframe or weapon, e.g. "Volt Prime", is in this rotation.
    pub fn has_prime(&self, name: &str) -> bool {
        self.warframes
            .iter()
            .chain(&self.weapons)
            .any(|p| p == name)
    }

    pub fn has_relic(&self, name: &str) -> bool {
        self.relics.iter().any(|r| r == name)
    }

    /// Search terms for the item database: the internal names without tier and letter,
    /// e.g. "VoidProjectionSevagothHydroidVault" (one request covers every tier).
    pub fn item_search_terms(&self) -> Vec<String> {
        let mut terms: Vec<String> = self
            .relic_ids
            .iter()
            .filter_map(|id| {
                let rest = id.get(2..)?; // "T4"
                let rest = rest.strip_suffix(|c: char| c.is_ascii_uppercase())?; // "A"
                Some(rest.to_owned())
            })
            .collect();
        terms.sort();
        terms.dedup();
        terms
    }

    /// Fill in [`Self::relics`] from item-database search results (a JSON array of items
    /// with `uniqueName` and `name`, e.g. "Axi B10 Intact"). Relics are kept in the
    /// trader's order (Lith to Axi).
    pub fn resolve_relics(&mut self, item_json: &[String]) -> Result<()> {
        let mut by_id: BTreeMap<String, String> = BTreeMap::new();
        for json in item_json {
            let items: Vec<RawItem> = serde_json::from_str(json)?;
            for i in items {
                let id = file_name(&i.unique_name);
                let Some(base) = strip_refinement(id) else {
                    continue;
                };
                let Some(name) = relic_display_name(&i.item) else {
                    continue;
                };
                by_id.entry(base.to_owned()).or_insert(name);
            }
        }
        self.relics = self
            .relic_ids
            .iter()
            .filter_map(|id| by_id.get(id).cloned())
            .collect();
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawVault {
    activation: Timestamp,
    expiry: Timestamp,
    #[serde(default)]
    location: String,
    #[serde(default)]
    inventory: Vec<RawItem>,
    #[serde(default)]
    schedule: Vec<RawScheduled>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawItem {
    unique_name: String,
    /// "item" in the trader data, "name" in the item database.
    #[serde(alias = "name")]
    item: String,
}

#[derive(Deserialize)]
struct RawScheduled {
    expiry: Timestamp,
    item: String,
}

/// Parse a `vaultTrader` response.
///
/// - `known_warframes` ("Volt Prime", ...) is used to read warframe names out of past
///   rotations' pack names.
/// - `weapon_names` maps a Prime weapon's internal name, e.g.
///   "/Lotus/Weapons/Tenno/Pistols/PrimeBallistica/PrimeBallistica", to its name. The
///   trader calls weapons "Prime Ballistica", so their names come from here.
pub fn parse(
    json: &str,
    known_warframes: &[String],
    weapon_names: &HashMap<String, String>,
) -> Result<Resurgence> {
    let raw: RawVault = serde_json::from_str(json)?;

    let mut warframes: Vec<String> = raw
        .inventory
        .iter()
        .filter(|i| i.unique_name.contains("/Powersuits/") && i.item.ends_with(" Prime"))
        .map(|i| i.item.clone())
        .collect();
    warframes.dedup();

    // A shop item's path has an extra "/StoreItems": "/Lotus/StoreItems/Weapons/..." is
    // the weapon "/Lotus/Weapons/...".
    let mut weapons: Vec<String> = raw
        .inventory
        .iter()
        .filter_map(|i| weapon_names.get(&i.unique_name.replacen("/StoreItems/", "/", 1)))
        .cloned()
        .collect();
    weapons.dedup();

    let mut relic_ids: Vec<String> = raw
        .inventory
        .iter()
        .filter(|i| i.unique_name.contains("VoidProjection"))
        .filter_map(|i| strip_refinement(file_name(&i.unique_name)))
        .map(str::to_owned)
        .collect();
    relic_ids.dedup();

    // Past rotations: packs that expired before this rotation started.
    let mut last_seen: BTreeMap<String, Timestamp> = BTreeMap::new();
    for s in raw.schedule.iter().filter(|s| s.expiry <= raw.activation) {
        for w in pack_warframes(&s.item, known_warframes) {
            let e = last_seen.entry(w.clone()).or_insert(s.expiry);
            *e = (*e).max(s.expiry);
        }
    }

    Ok(Resurgence {
        activation: raw.activation,
        expiry: raw.expiry,
        location: raw.location,
        warframes,
        weapons,
        relics: Vec::new(),
        relic_ids,
        last_seen,
    })
}

/// "/Lotus/Types/Game/Projections/T1VoidProjectionXVaultABronze" -> "T1VoidProjectionXVaultABronze"
fn file_name(unique_name: &str) -> &str {
    unique_name.rsplit('/').next().unwrap_or(unique_name)
}

/// "T1VoidProjectionXVaultABronze" -> "T1VoidProjectionXVaultA". Bronze to Platinum are
/// the refinement levels (Intact to Radiant); the relic is the same.
fn strip_refinement(id: &str) -> Option<&str> {
    if !id.contains("VoidProjection") {
        return None;
    }
    ["Bronze", "Silver", "Gold", "Platinum"]
        .iter()
        .find_map(|r| id.strip_suffix(r))
}

/// "Axi B10 Intact" -> "Axi B10 Relic", the spelling the drop tables use.
fn relic_display_name(item: &str) -> Option<String> {
    let base = ["Intact", "Exceptional", "Flawless", "Radiant"]
        .iter()
        .find_map(|r| item.strip_suffix(&format!(" {r}")))?;
    Some(format!("{base} Relic"))
}

/// "M P V Nidus Saryn Prime Dual Pack" -> ["Nidus Prime", "Saryn Prime"]
fn pack_warframes<'a>(item: &str, known: &'a [String]) -> Vec<&'a String> {
    let Some(rest) = item.strip_prefix("M P V ") else {
        return Vec::new();
    };
    let Some((names, _)) = rest.split_once(" Prime") else {
        return Vec::new();
    };
    let words: Vec<&str> = names.split_whitespace().collect();
    known
        .iter()
        .filter(|w| {
            let base = w.strip_suffix(" Prime").unwrap_or(w);
            words.contains(&base)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Vec<String> {
        [
            "Hydroid Prime",
            "Nidus Prime",
            "Saryn Prime",
            "Sevagoth Prime",
            "Volt Prime",
        ]
        .map(String::from)
        .to_vec()
    }

    #[test]
    fn parses_live_sample() {
        let json = include_str!("../tests/data/vault_trader.json");
        let weapon_names = HashMap::from([(
            "/Lotus/Weapons/Tenno/Pistols/PrimeBallistica/PrimeBallistica".to_owned(),
            "Ballistica Prime".to_owned(),
        )]);
        let mut r = parse(json, &known(), &weapon_names).unwrap();
        assert_eq!(r.warframes, ["Sevagoth Prime", "Hydroid Prime"]);
        assert_eq!(r.weapons, ["Ballistica Prime"]);
        assert!(r.has_prime("Ballistica Prime") && r.has_prime("Hydroid Prime"));
        assert!(!r.has_prime("Volt Prime"));
        assert!(r.location.contains("Maroo"));
        // Nidus + Saryn were the previous rotation.
        assert_eq!(
            r.last_seen["Nidus Prime"].to_string(),
            "2026-11-26T19:00:00Z"
        );
        assert!(
            !r.last_seen.contains_key("Sevagoth Prime"),
            "current rotation isn't history"
        );
        assert!(r.is_active("2026-12-21T00:00:00Z".parse().unwrap()));
        assert!(!r.is_active("2027-01-08T00:00:00Z".parse().unwrap()));

        assert_eq!(r.relic_ids.len(), 6);
        assert_eq!(
            r.item_search_terms(),
            ["VoidProjectionSevagothHydroidVault"]
        );
        let items = include_str!("../tests/data/vault_items.json").to_owned();
        r.resolve_relics(&[items]).unwrap();
        assert_eq!(
            r.relics,
            [
                "Lith S20 Relic",
                "Meso E8 Relic",
                "Neo N25 Relic",
                "Neo H5 Relic",
                "Axi B10 Relic",
                "Axi N14 Relic"
            ]
        );
        assert!(r.has_relic("Axi B10 Relic"));
    }

    #[test]
    fn names() {
        assert_eq!(
            strip_refinement("T3VoidProjectionSevagothHydroidVaultBBronze"),
            Some("T3VoidProjectionSevagothHydroidVaultB")
        );
        assert_eq!(strip_refinement("PrimeBallistica"), None);
        assert_eq!(
            relic_display_name("Neo H5 Radiant").as_deref(),
            Some("Neo H5 Relic")
        );
        let k = known();
        let got: Vec<_> = pack_warframes("M P V Volt Saryn Prime Dual Pack", &k);
        assert_eq!(got, [&k[2], &k[4]]);
        assert!(pack_warframes("Last Chance Item C", &k).is_empty());
    }
}
