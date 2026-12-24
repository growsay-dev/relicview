//! Traders on a schedule: Baro Ki'Teer, Darvo's daily deal and Teshin's Steel Path
//! Honors. (Varzia's Prime Resurgence is [`crate::Resurgence`].)

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::shared_lib::json::{array, number, text, timestamp};

/// Baro Ki'Teer, the Void Trader: arrives every two weeks for two days.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoidTrader {
    /// e.g. "Kronia Relay (Saturn)".
    pub location: String,
    pub arrives: Timestamp,
    pub leaves: Timestamp,
    /// What he sells. Empty until he arrives.
    pub stock: Vec<TraderItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraderItem {
    pub name: String,
    pub ducats: Option<u64>,
    pub credits: Option<u64>,
}

/// Darvo's daily deal in the Market.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyDeal {
    pub item: String,
    pub sale_price: Option<u64>,
    pub original_price: Option<u64>,
    /// Percent off.
    pub discount: Option<u64>,
    pub sold: Option<u64>,
    pub total: Option<u64>,
    pub expiry: Timestamp,
}

/// Teshin's Steel Path Honors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SteelPathHonors {
    /// This week's rotating reward, e.g. "Rifle Riven Mod".
    pub reward: String,
    /// Its price in Steel Essence.
    pub cost: Option<u64>,
    /// The whole rotation, in order, with prices.
    pub rotation: Vec<(String, Option<u64>)>,
    /// What's always for sale.
    pub evergreens: Vec<(String, Option<u64>)>,
    pub expiry: Timestamp,
}

/// Every Void Trader the data lists (normally one), soonest first.
pub(super) fn read_void_traders(root: &Value) -> Vec<VoidTrader> {
    let many = array(root, "voidTraders");
    let traders: Vec<&Value> = if many.is_empty() {
        root.get("voidTrader").into_iter().collect()
    } else {
        many.iter().collect()
    };
    let mut traders: Vec<VoidTrader> = traders
        .into_iter()
        .filter_map(|t| {
            Some(VoidTrader {
                location: text(t, "location")?,
                arrives: timestamp(t, "activation")?,
                leaves: timestamp(t, "expiry")?,
                stock: array(t, "inventory")
                    .iter()
                    .filter_map(|item| {
                        Some(TraderItem {
                            name: text(item, "item")?,
                            ducats: number(item, "ducats").map(|n| n as u64),
                            credits: number(item, "credits").map(|n| n as u64),
                        })
                    })
                    .collect(),
            })
        })
        .collect();
    traders.sort_by_key(|t| t.arrives);
    traders
}

pub(super) fn read_daily_deals(root: &Value) -> Vec<DailyDeal> {
    let count = |deal: &Value, field: &str| number(deal, field).map(|n| n as u64);
    array(root, "dailyDeals")
        .iter()
        .filter_map(|deal| {
            Some(DailyDeal {
                item: text(deal, "item")?,
                sale_price: count(deal, "salePrice"),
                original_price: count(deal, "originalPrice"),
                discount: count(deal, "discount"),
                sold: count(deal, "sold"),
                total: count(deal, "total"),
                expiry: timestamp(deal, "expiry")?,
            })
        })
        .collect()
}

pub(super) fn read_steel_path(root: &Value) -> Option<SteelPathHonors> {
    let steel_path = root.get("steelPath")?;
    let priced = |field: &str| -> Vec<(String, Option<u64>)> {
        array(steel_path, field)
            .iter()
            .filter_map(|r| Some((text(r, "name")?, number(r, "cost").map(|c| c as u64))))
            .collect()
    };
    let current = steel_path.get("currentReward")?;
    Some(SteelPathHonors {
        reward: text(current, "name")?,
        cost: number(current, "cost").map(|c| c as u64),
        rotation: priced("rotation"),
        evergreens: priced("evergreens"),
        expiry: timestamp(steel_path, "expiry")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_baro_darvo_and_teshin() {
        let root = json!({
            "voidTraders": [{"location": "Kronia Relay (Saturn)",
                "activation": "2026-12-25T14:00:00Z", "expiry": "2026-12-27T14:00:00Z",
                "inventory": [{"item": "Primed Flow", "ducats": 350, "credits": 110000}]}],
            "dailyDeals": [{"item": "Ranger", "originalPrice": 325, "salePrice": 195,
                "discount": 40, "sold": 5, "total": 100, "expiry": "2026-12-25T05:00:00Z"}],
            "steelPath": {"currentReward": {"name": "Rifle Riven Mod", "cost": 75},
                "expiry": "2026-12-27T23:59:59Z",
                "rotation": [{"name": "Umbra Forma Blueprint", "cost": 150}],
                "evergreens": [{"name": "Veiled Riven Cipher", "cost": 20}]}
        });
        let baro = &read_void_traders(&root)[0];
        assert_eq!(baro.stock[0].ducats, Some(350));
        assert_eq!(read_daily_deals(&root)[0].discount, Some(40));
        let honors = read_steel_path(&root).unwrap();
        assert_eq!(honors.cost, Some(75));
        assert_eq!(honors.rotation[0].0, "Umbra Forma Blueprint");
        assert_eq!(honors.evergreens[0].1, Some(20));
    }
}
