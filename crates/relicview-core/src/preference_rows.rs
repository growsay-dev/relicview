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
//!
//! Versions before 0.4.2 had custom colors only for the two highlights, as an
//! "automatic" switch and a color each (`resurgence_color_auto`, `resurgence_color`).
//! [`from_rows`] moves those into `colors.resurgence` and `colors.prime_legends`.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::models::Preferences;

/// The key of the single row older versions saved everything in.
pub const OLD_SINGLE_ROW_KEY: &str = "preferences";

/// The two highlight colors before 0.4.2: (its "automatic" option, its color option,
/// its option in `colors` now).
const OLD_COLOR_OPTIONS: [(&str, &str, &str); 2] = [
    ("resurgence_color_auto", "resurgence_color", "resurgence"),
    (
        "prime_legends_color_auto",
        "prime_legends_color",
        "prime_legends",
    ),
];

/// Rows older versions wrote that are read once, then deleted.
pub fn obsolete_row_keys() -> impl Iterator<Item = &'static str> {
    let old_colors = OLD_COLOR_OPTIONS
        .iter()
        .flat_map(|&(auto, color, _)| [auto, color]);
    std::iter::once(OLD_SINGLE_ROW_KEY).chain(old_colors)
}

/// The rows for `prefs`: option key → JSON value, one for every option.
pub fn to_rows(prefs: &Preferences) -> BTreeMap<String, String> {
    flatten(prefs)
        .into_iter()
        .map(|(key, value)| (key, value.to_string()))
        .collect()
}

/// Whether `rows` are missing an option (or still have rows an older version wrote), so
/// they need writing out in full.
pub fn needs_rewrite(rows: &BTreeMap<String, String>) -> bool {
    obsolete_row_keys().any(|key| rows.contains_key(key))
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
        .and_then(|json| serde_json::from_str::<Map<String, Value>>(json).ok())
        .and_then(|mut old| {
            move_old_colors(&mut old);
            serde_json::from_value::<Preferences>(Value::Object(old)).ok()
        })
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
    move_old_colors(&mut object);
    serde_json::from_value(Value::Object(object)).unwrap_or_default()
}

/// Move the old highlight color options (see [`OLD_COLOR_OPTIONS`]) into `colors`. A
/// color counts only if its "automatic" option was off, and never replaces one already
/// in `colors`.
fn move_old_colors(object: &mut Map<String, Value>) {
    for (auto_key, color_key, new_key) in OLD_COLOR_OPTIONS {
        let auto = object.remove(auto_key);
        let color = object.remove(color_key);
        let custom = match (auto, color) {
            (Some(Value::Bool(false)), Some(Value::String(color))) => color,
            _ => continue,
        };
        let new_option = format!("colors.{new_key}");
        let already_set = object
            .get("colors")
            .and_then(|colors| colors.get(new_key))
            .is_some_and(|value| !value.is_null());
        if !already_set {
            insert(object, &new_option, Value::String(custom));
        }
    }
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
    use crate::models::{ArsenalKind, ListOrder, Refinement};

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
        prefs
            .last_opened
            .set(ArsenalKind::Warframe, "Kullervo Prime");
        let saved = to_rows(&prefs);
        assert_eq!(saved.len(), defaults.len());
        assert_eq!(saved["last_opened.warframe"], "\"Kullervo Prime\"");
        assert_eq!(saved["last_opened.melee"], "null");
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
    fn old_highlight_colors_move_into_colors() {
        // 0.4.0 and 0.4.1 rows: a custom Prime Resurgence color, an automatic Prime
        // Legends one (its leftover color doesn't count).
        let saved = rows(&[
            ("resurgence_color_auto", "false"),
            ("resurgence_color", "\"#AA5500\""),
            ("prime_legends_color_auto", "true"),
            ("prime_legends_color", "\"#123456\""),
        ]);
        let prefs = from_rows(&saved);
        assert_eq!(prefs.colors.resurgence.as_deref(), Some("#AA5500"));
        assert_eq!(prefs.colors.prime_legends, None);
        assert!(needs_rewrite(
            &to_rows(&prefs).into_iter().chain(saved).collect()
        ));
        assert!(!to_rows(&prefs).contains_key("resurgence_color"));

        // The single row from before 0.4.
        let old = rows(&[(
            OLD_SINGLE_ROW_KEY,
            r##"{"prime_legends_color_auto":false,"prime_legends_color":"#00AA88"}"##,
        )]);
        assert_eq!(
            from_rows(&old).colors.prime_legends.as_deref(),
            Some("#00AA88")
        );
    }

    #[test]
    fn a_color_already_in_colors_wins() {
        let saved = rows(&[
            ("colors.resurgence", "\"#FFFFFF\""),
            ("resurgence_color_auto", "false"),
            ("resurgence_color", "\"#AA5500\""),
        ]);
        assert_eq!(
            from_rows(&saved).colors.resurgence.as_deref(),
            Some("#FFFFFF")
        );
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
