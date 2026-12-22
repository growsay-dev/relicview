//! Prime Resurgence: Varzia's rotating stock of vaulted Primes at Maroo's Bazaar.
//!
//! Source: warframestat.us `vaultTrader` (live game state). Warframes are recognised by
//! their internal path (`/Powersuits/`), and past rotations by the "M P V <names> Prime
//! ... Pack" schedule entries.
//!
//! Varzia's relics are ordinary relics under special internal names, e.g.
//! `T4VoidProjectionSevagothHydroidVaultABronze` is Axi B10 (Intact). The trader data only
//! has those internal names, so [`Resurgence::resolve_relics`] looks them up in the
//! warframestat.us item database to get the real relic names.

use std::collections::BTreeMap;

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resurgence {
    pub activation: DateTime<Utc>,
    pub expiry: DateTime<Utc>,
    /// Where Varzia is, e.g. "Maroo's Bazaar (Mars)".
    pub location: String,
    /// Featured Prime warframes, e.g. "Sevagoth Prime".
    pub warframes: Vec<String>,
    /// Real names of the relics sold for Aya, e.g. "Axi B10 Relic". Empty until
    /// [`Resurgence::resolve_relics`] has run.
    pub relics: Vec<String>,
    /// Internal names of the relics sold, without refinement, e.g.
    /// "T4VoidProjectionSevagothHydroidVaultA".
    pub relic_ids: Vec<String>,
    /// For each warframe seen in an earlier rotation: when its latest one ended.
    pub last_seen: BTreeMap<String, DateTime<Utc>>,
}

impl Resurgence {
    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.activation <= now && now < self.expiry
    }

    pub fn has_warframe(&self, name: &str) -> bool {
        self.warframes.iter().any(|w| w == name)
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
    activation: DateTime<Utc>,
    expiry: DateTime<Utc>,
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
    expiry: DateTime<Utc>,
    item: String,
}

/// Parse a `vaultTrader` response. `known_warframes` ("Volt Prime", ...) is used to read
/// warframe names out of past rotations' pack names.
pub fn parse(json: &str, known_warframes: &[String]) -> Result<Resurgence> {
    let raw: RawVault = serde_json::from_str(json)?;

    let mut warframes: Vec<String> = raw
        .inventory
        .iter()
        .filter(|i| i.unique_name.contains("/Powersuits/") && i.item.ends_with(" Prime"))
        .map(|i| i.item.clone())
        .collect();
    warframes.dedup();

    let mut relic_ids: Vec<String> = raw
        .inventory
        .iter()
        .filter(|i| i.unique_name.contains("VoidProjection"))
        .filter_map(|i| strip_refinement(file_name(&i.unique_name)))
        .map(str::to_owned)
        .collect();
    relic_ids.dedup();

    // Past rotations: packs that expired before this rotation started.
    let mut last_seen: BTreeMap<String, DateTime<Utc>> = BTreeMap::new();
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
        let mut r = parse(json, &known()).unwrap();
        assert_eq!(r.warframes, ["Sevagoth Prime", "Hydroid Prime"]);
        assert!(r.location.contains("Maroo"));
        // Nidus + Saryn were the previous rotation.
        assert_eq!(
            r.last_seen["Nidus Prime"].to_rfc3339(),
            "2026-11-26T19:00:00+00:00"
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
