//! Preferences stored one row per option in the `preferences` table.
//!
//! Each row is `key` = the option's name, `value` = its value as JSON (e.g. `true`,
//! `"Source"`, `["Survival","Defense"]`). Options inside a group get a dotted key, e.g.
//! `chances.refinement`. Every option has a row, set or not: reading the preferences
//! writes any that are missing (a new install, or an option added by an update), so the
//! table always shows every setting. A row that's missing anyway, or can't be read, means
//! "the default".
//!
//! Versions before 0.4 kept every preference in one row, `preferences`, holding the
//! whole struct as JSON. [`from_rows`] still reads that row, so the first save after an
//! update splits it into one row per option (see `RelicService::preferences`).

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::models::Preferences;

/// The key of the single row older versions saved everything in.
pub const OLD_SINGLE_ROW_KEY: &str = "preferences";

/// The rows for `prefs`: option key → JSON value, one for every option.
pub fn to_rows(prefs: &Preferences) -> BTreeMap<String, String> {
    flatten(prefs)
        .into_iter()
        .map(|(key, value)| (key, value.to_string()))
        .collect()
}

/// Whether `rows` are missing an option (or are still the old single row), so they
/// need writing out in full.
pub fn needs_rewrite(rows: &BTreeMap<String, String>) -> bool {
    rows.contains_key(OLD_SINGLE_ROW_KEY)
        || flatten(&Preferences::default())
            .keys()
            .any(|key| !rows.contains_key(key))
}

/// The preferences in `rows`. Rows that can't be read (a value of the wrong type, a
/// removed option) are skipped, so one bad row only resets that option.
pub fn from_rows(rows: &BTreeMap<String, String>) -> Preferences {
    // The old single row first: it's the whole struct, read with serde's aliases for
    // options that were renamed.
    let mut object = rows
        .get(OLD_SINGLE_ROW_KEY)
        .and_then(|json| serde_json::from_str::<Preferences>(json).ok())
        .map(|old| unflatten(flatten(&old)))
        .unwrap_or_default();

    for (key, json) in rows {
        if key == OLD_SINGLE_ROW_KEY {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(json) else {
            tracing::warn!("preference {key} isn't JSON, using its default");
            continue;
        };
        let mut candidate = object.clone();
        insert(&mut candidate, key, value);
        if serde_json::from_value::<Preferences>(Value::Object(candidate.clone())).is_ok() {
            object = candidate;
        } else {
            tracing::warn!("preference {key} has an unexpected value, using its default");
        }
    }
    serde_json::from_value(Value::Object(object)).unwrap_or_default()
}

/// `prefs` as option key → value, with groups (JSON objects) spread out as
/// `group.option`.
fn flatten(prefs: &Preferences) -> BTreeMap<String, Value> {
    let Ok(Value::Object(top)) = serde_json::to_value(prefs) else {
        unreachable!("Preferences serializes to a JSON object");
    };
    let mut flat = BTreeMap::new();
    for (key, value) in top {
        match value {
            Value::Object(group) => {
                for (inner, value) in group {
                    flat.insert(format!("{key}.{inner}"), value);
                }
            }
            value => {
                flat.insert(key, value);
            }
        }
    }
    flat
}

/// The reverse of [`flatten`].
fn unflatten(flat: BTreeMap<String, Value>) -> Map<String, Value> {
    let mut object = Map::new();
    for (key, value) in flat {
        insert(&mut object, &key, value);
    }
    object
}

/// Put `value` at `key` ("option" or "group.option") in `object`.
fn insert(object: &mut Map<String, Value>, key: &str, value: Value) {
    match key.split_once('.') {
        Some((group, inner)) => {
            let group = object
                .entry(group)
                .or_insert_with(|| Value::Object(Map::new()));
            if !group.is_object() {
                *group = Value::Object(Map::new());
            }
            if let Value::Object(group) = group {
                group.insert(inner.to_owned(), value);
            }
        }
        None => {
            object.insert(key.to_owned(), value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ListOrder, Refinement};

    fn rows(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn every_option_gets_a_row_and_they_read_back() {
        let defaults = to_rows(&Preferences::default());
        assert!(defaults.contains_key("light_mode"));
        assert!(defaults.contains_key("chances.squad_size"));
        assert!(!needs_rewrite(&defaults));
        assert_eq!(from_rows(&defaults), Preferences::default());

        let mut prefs = Preferences {
            light_mode: true,
            relic_list_order: ListOrder::Source,
            ..Default::default()
        };
        prefs.chances.refinement = Refinement::Radiant;
        prefs.mission_types.insert("Survival".to_owned());
        let saved = to_rows(&prefs);
        assert_eq!(saved.len(), defaults.len());
        assert_eq!(saved["chances.refinement"], "\"Radiant\"");
        assert_eq!(saved["light_mode"], "true");
        assert_eq!(saved["mission_types"], "[\"Survival\"]");
        assert_eq!(from_rows(&saved), prefs);
    }

    #[test]
    fn missing_rows_mean_the_default_and_ask_for_a_rewrite() {
        assert!(needs_rewrite(&BTreeMap::new()));
        assert_eq!(from_rows(&BTreeMap::new()), Preferences::default());
        let mut saved = to_rows(&Preferences::default());
        saved.remove("history_size");
        assert!(needs_rewrite(&saved));
        let old = rows(&[(OLD_SINGLE_ROW_KEY, "{}")]);
        assert!(needs_rewrite(&old));
    }

    #[test]
    fn the_old_single_row_still_loads_with_renamed_options() {
        let old = rows(&[(
            OLD_SINGLE_ROW_KEY,
            r#"{"hide_vaulted_warframes":true,"auto_update":false,"chances":{"squad_size":2}}"#,
        )]);
        let prefs = from_rows(&old);
        assert!(prefs.hide_vaulted_primes);
        assert!(!prefs.check_for_updates_at_startup);
        assert_eq!(prefs.chances.squad_size, 2);
        assert_eq!(prefs.chances.refinement, Refinement::Intact);
    }

    #[test]
    fn a_bad_row_only_resets_its_own_option() {
        let saved = rows(&[
            ("light_mode", "\"very\""),
            ("history_size", "not json"),
            ("sidebar_collapsed", "true"),
            ("removed_option", "1"),
        ]);
        let prefs = from_rows(&saved);
        assert!(prefs.sidebar_collapsed);
        assert!(!prefs.light_mode);
        assert_eq!(prefs.history_size, Preferences::default().history_size);
    }
}
