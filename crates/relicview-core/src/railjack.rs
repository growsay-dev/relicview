//! Railjack missions take place in a planet's Proxima (e.g. "Venus Proxima"), but the
//! drop data files most of them under the bare planet ("Venus"), which reads like a
//! normal star-chart mission. Only the Veil Proxima has its full name there.
//!
//! Each Railjack node can appear several times in the data: the mission itself
//! ("Beacon Shield Ring", game mode "Skirmish"), its bonus rewards ("Beacon Shield Ring
//! (Extra)") and its caches ("Beacon Shield Ring (Caches)", game mode "Caches"). Every
//! Railjack mission, including Volatile and Orphix ones, has the game mode "Skirmish",
//! and no other mission does. The caches can't be recognized by game mode, because
//! regular Sabotage caches (e.g. "Ishtar (Caches)") use "Caches" too, so they're
//! recognized by their node: a node is a Railjack node if it has a Skirmish mission.

use std::collections::HashSet;

/// Game mode the drop data gives every Railjack mission.
pub const RAILJACK_GAME_MODE: &str = "Skirmish";

/// The names of all Railjack nodes, e.g. "Beacon Shield Ring".
#[derive(Debug, Default, Clone)]
pub struct RailjackNodes {
    names: HashSet<String>,
}

impl RailjackNodes {
    /// Collect the Railjack nodes from `(node, game mode)` pairs of every mission.
    pub fn from_missions<'a>(missions: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let names = missions
            .into_iter()
            .filter(|(_, game_mode)| *game_mode == RAILJACK_GAME_MODE)
            .map(|(node, _)| node_without_suffix(node).to_owned())
            .collect();
        Self { names }
    }

    /// Whether `node` (e.g. "Beacon Shield Ring (Caches)") is on a Railjack node.
    pub fn contains(&self, node: &str) -> bool {
        self.names.contains(node_without_suffix(node))
    }

    /// The planet as players know it: "Venus" -> "Venus Proxima" for Railjack nodes.
    /// Other nodes, and names that already say "Proxima", are unchanged.
    pub fn planet_name(&self, planet: &str, node: &str) -> String {
        if self.contains(node) && !planet.ends_with(" Proxima") {
            format!("{planet} Proxima")
        } else {
            planet.to_owned()
        }
    }

    /// The same for a place in search results, which are written
    /// "Venus/Beacon Shield Ring (Caches), Rot A" (planet / node, rotation).
    pub fn place_name(&self, place: &str) -> String {
        match place.split_once('/') {
            Some((planet, node_and_rest)) => {
                format!(
                    "{}/{node_and_rest}",
                    self.planet_name(planet, node_and_rest)
                )
            }
            None => place.to_owned(),
        }
    }
}

/// "Beacon Shield Ring (Caches), Rot A" -> "Beacon Shield Ring".
pub(crate) fn node_without_suffix(node: &str) -> &str {
    let end = node.find([',', '(']).unwrap_or(node.len());
    node[..end].trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes() -> RailjackNodes {
        RailjackNodes::from_missions([
            ("Beacon Shield Ring", "Skirmish"),
            ("Beacon Shield Ring (Extra)", "Skirmish"),
            ("Erato", "Skirmish"),
            ("Ishtar", "Sabotage"),
        ])
    }

    #[test]
    fn railjack_nodes_get_proxima_including_caches() {
        let nodes = nodes();
        assert_eq!(
            nodes.planet_name("Venus", "Beacon Shield Ring"),
            "Venus Proxima"
        );
        assert_eq!(
            nodes.planet_name("Venus", "Beacon Shield Ring (Caches)"),
            "Venus Proxima"
        );
        assert_eq!(
            nodes.planet_name("Veil Proxima", "Erato (Caches)"),
            "Veil Proxima"
        );
        assert_eq!(nodes.planet_name("Venus", "Ishtar (Caches)"), "Venus");
    }

    #[test]
    fn search_places_get_proxima() {
        let nodes = nodes();
        assert_eq!(
            nodes.place_name("Venus/Beacon Shield Ring (Skirmish), Rot A"),
            "Venus Proxima/Beacon Shield Ring (Skirmish), Rot A"
        );
        assert_eq!(
            nodes.place_name("Venus/Beacon Shield Ring (Caches), Rot B"),
            "Venus Proxima/Beacon Shield Ring (Caches), Rot B"
        );
        assert_eq!(
            nodes.place_name("Veil Proxima/Erato (Skirmish)"),
            "Veil Proxima/Erato (Skirmish)"
        );
        assert_eq!(
            nodes.place_name("Venus/Ishtar (Caches), Rot A"),
            "Venus/Ishtar (Caches), Rot A"
        );
        assert_eq!(nodes.place_name("Axi A6 Relic"), "Axi A6 Relic");
    }
}
