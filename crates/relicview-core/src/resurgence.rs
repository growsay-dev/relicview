//! Prime Resurgence: Varzia's rotating stock of vaulted Primes at Maroo's Bazaar.
//!
//! Source: warframestat.us `vaultTrader` (live game state). Warframes are recognised by
//! their internal path (`/Powersuits/`), Resurgence relics by `VoidProjection` (T1-T4 =
//! Lith-Axi), and past rotations by the "M P V <names> Prime ... Pack" schedule entries.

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
    /// Resurgence relics sold for Aya, e.g. "Lith Sevagoth Hydroid Vault A".
    pub relics: Vec<String>,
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

    let mut relics: Vec<String> = raw
        .inventory
        .iter()
        .filter(|i| i.unique_name.contains("VoidProjection"))
        .filter_map(|i| relic_name(&i.item))
        .collect();
    relics.dedup();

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
        relics,
        last_seen,
    })
}

/// "T1 Void Projection Sevagoth Hydroid Vault A Bronze" -> "Lith Sevagoth Hydroid Vault A"
fn relic_name(item: &str) -> Option<String> {
    let (tier, rest) = item.split_once(" Void Projection ")?;
    let tier = match tier {
        "T1" => "Lith",
        "T2" => "Meso",
        "T3" => "Neo",
        "T4" => "Axi",
        _ => return None,
    };
    // Bronze/Silver/Gold/Platinum are the refinement levels; the relic is the same.
    let base = ["Bronze", "Silver", "Gold", "Platinum"]
        .iter()
        .find_map(|r| rest.strip_suffix(&format!(" {r}")))
        .unwrap_or(rest);
    Some(format!("{tier} {base}"))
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
        let r = parse(json, &known()).unwrap();
        assert_eq!(r.warframes, ["Sevagoth Prime", "Hydroid Prime"]);
        assert!(
            r.relics
                .contains(&"Lith Sevagoth Hydroid Vault A".to_string())
        );
        assert!(
            r.relics
                .contains(&"Axi Sevagoth Hydroid Vault B".to_string())
        );
        assert_eq!(r.relics.len(), 6);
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
    }

    #[test]
    fn names() {
        assert_eq!(
            relic_name("T3 Void Projection Sevagoth Hydroid Vault B Bronze").as_deref(),
            Some("Neo Sevagoth Hydroid Vault B")
        );
        assert_eq!(relic_name("Prime Ballistica"), None);
        let k = known();
        let got: Vec<_> = pack_warframes("M P V Volt Saryn Prime Dual Pack", &k);
        assert_eq!(got, [&k[2], &k[4]]);
        assert!(pack_warframes("Last Chance Item C", &k).is_empty());
    }
}
