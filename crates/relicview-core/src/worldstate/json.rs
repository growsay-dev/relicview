//! Small helpers for reading the world state's JSON leniently: a missing or odd field
//! gives `None` instead of failing the whole part.

use jiff::Timestamp;
use serde_json::Value;

/// A non-empty, trimmed text field.
pub fn text(value: &Value, field: &str) -> Option<String> {
    let s = value.get(field)?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// A time field ("2026-12-24T03:11:00.000Z").
pub fn timestamp(value: &Value, field: &str) -> Option<Timestamp> {
    value.get(field)?.as_str()?.parse().ok()
}

/// A number field, also accepting numbers written as text ("69.00", "12%").
pub fn number(value: &Value, field: &str) -> Option<f64> {
    match value.get(field)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().trim_end_matches('%').parse().ok(),
        _ => None,
    }
    .filter(|n| n.is_finite())
}

pub fn flag(value: &Value, field: &str) -> bool {
    value.get(field).and_then(Value::as_bool).unwrap_or(false)
}

/// The elements of an array field (none if it's missing).
pub fn array<'a>(value: &'a Value, field: &str) -> &'a [Value] {
    value
        .get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// Every text element of an array field.
pub fn texts(value: &Value, field: &str) -> Vec<String> {
    array(value, field)
        .iter()
        .filter_map(|v| v.as_str())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

/// A reward as one line, e.g. "Forma Umbra + Weapon Primary Arcane Unlocker + 10,000
/// credits". Uses the API's own text when it has one.
pub fn reward_text(reward: &Value) -> Option<String> {
    if let Some(text) = text(reward, "asString") {
        return Some(text);
    }
    let mut parts: Vec<String> = Vec::new();
    for counted in array(reward, "countedItems") {
        let Some(name) = text(counted, "type").or_else(|| text(counted, "key")) else {
            continue;
        };
        match counted.get("count").and_then(Value::as_u64) {
            Some(count) if count > 1 => parts.push(format!("{count} × {name}")),
            _ => parts.push(name),
        }
    }
    parts.extend(texts(reward, "items"));
    if let Some(credits) = reward.get("credits").and_then(Value::as_u64)
        && credits > 0
    {
        parts.push(format!("{} credits", thousands(credits)));
    }
    (!parts.is_empty()).then(|| parts.join(" + "))
}

/// 10000 -> "10,000".
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Undo the API's spaced-out internal names: "D T_ I N T E R C E P T I O N" or
/// "DT_INTERCEPTION" -> "Interception", "N C_ Void Aberration" -> "Void Aberration".
pub fn tidy_name(raw: &str, prefix: &str) -> String {
    // Letters separated by single spaces ("C T_ L A B") are one word.
    let squashed: String = if raw
        .split(' ')
        .all(|piece| piece.chars().count() <= 2 || piece.contains('_'))
    {
        raw.replace(' ', "")
    } else {
        raw.to_owned()
    };
    let rest = squashed.strip_prefix(prefix).unwrap_or(&squashed);
    // A leftover two-letter prefix like "NC_" or "N C_" in front of a real name.
    let rest = match rest.split_once('_') {
        Some((head, tail)) if head.replace(' ', "").len() <= 2 && !tail.is_empty() => tail,
        _ => rest,
    };
    if rest.contains('_') || rest.chars().all(|c| !c.is_lowercase()) {
        // SHOUTING_SNAKE -> "Shouting Snake"
        rest.split('_')
            .filter(|w| !w.is_empty())
            .map(|w| {
                let lower = w.to_lowercase();
                let mut chars = lower.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().chain(chars).collect(),
                    None => String::new(),
                }
            })
            .collect::<Vec<String>>()
            .join(" ")
    } else {
        rest.trim().to_owned()
    }
}

/// Keep the first copy of each item, in order.
pub fn dedup_in_order(items: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter(|item| seen.insert(item.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewards_read_as_one_line() {
        let reward = serde_json::json!({
            "countedItems": [{"type": "Forma Umbra", "count": 1}, {"type": "Fieldron", "count": 3}],
            "items": ["Orokin Catalyst"], "credits": 10000
        });
        assert_eq!(
            reward_text(&reward).as_deref(),
            Some("Forma Umbra + 3 × Fieldron + Orokin Catalyst + 10,000 credits")
        );
        assert_eq!(reward_text(&serde_json::json!({"credits": 0})), None);
    }

    #[test]
    fn internal_names_are_tidied() {
        assert_eq!(
            tidy_name("D T_ I N T E R C E P T I O N", "DT_"),
            "Interception"
        );
        assert_eq!(tidy_name("DT_SHRINE_DEFENSE", "DT_"), "Shrine Defense");
        assert_eq!(tidy_name("N C_ Void Aberration", ""), "Void Aberration");
        assert_eq!(tidy_name("Horse Combat Only", ""), "Horse Combat Only");
        assert_eq!(tidy_name("C T_ L A B", "CT_"), "Lab");
        assert_eq!(thousands(1234567), "1,234,567");
    }
}
