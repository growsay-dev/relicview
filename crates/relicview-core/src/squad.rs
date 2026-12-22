//! Drop chances for a whole squad opening the same relic.
//!
//! In a Void Fissure every player opens their own relic, and at the end each player may
//! pick any reward that was revealed in the squad. So when everyone brings the same relic
//! at the same refinement (a "radshare"), you get an item if *at least one* player's
//! relic reveals it:
//!
//! ```text
//! squad chance = 1 - (1 - single chance) ^ players
//! ```
//!
//! For example, a 2% Rare becomes about 7.8% in a squad of 4.

/// Fewest players in a squad (solo).
pub const MIN_PLAYERS: u8 = 1;
/// Most players in a squad.
pub const MAX_PLAYERS: u8 = 4;
/// Squad size used until the player picks one.
pub const DEFAULT_PLAYERS: u8 = 4;

/// Percent chance that at least one of `players` relics reveals an item, given the
/// percent chance for one relic. `players` outside 1-4 is clamped.
pub fn chance_for_squad(single_relic_percent: f64, players: u8) -> f64 {
    let players = players.clamp(MIN_PLAYERS, MAX_PLAYERS);
    if players == 1 {
        // Exactly the relic's own chance (the formula below would add rounding noise).
        return single_relic_percent;
    }
    let one_relic_misses = 1.0 - single_relic_percent / 100.0;
    let every_relic_misses = one_relic_misses.powi(i32::from(players));
    (1.0 - every_relic_misses) * 100.0
}

/// Whether a drop-table "place" is a relic (its rows are relic contents), e.g.
/// "Axi A6 Relic" or "Axi A6 Relic (Radiant)", as opposed to a mission.
pub fn is_relic_place(place: &str) -> bool {
    let without_refinement = match place.split_once(" (") {
        Some((name, _refinement)) => name,
        None => place,
    };
    without_refinement.ends_with(" Relic")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn solo_is_unchanged() {
        assert_eq!(chance_for_squad(25.33, 1), 25.33);
        assert_eq!(chance_for_squad(2.0, 1), 2.0);
    }

    #[test]
    fn squad_of_four() {
        // 1 - 0.98^4
        assert!(close(chance_for_squad(2.0, 4), 7.763_184));
        // 1 - 0.9^4
        assert!(close(chance_for_squad(10.0, 4), 34.39));
    }

    #[test]
    fn recognises_relic_places() {
        assert!(is_relic_place("Axi A6 Relic"));
        assert!(is_relic_place("Axi A6 Relic (Radiant)"));
        assert!(!is_relic_place("Earth/Mantle (Excavation), Rotation A"));
        assert!(!is_relic_place("Void/Mot (Survival), Rotation C"));
    }

    #[test]
    fn out_of_range_is_clamped() {
        assert!(close(chance_for_squad(10.0, 0), 10.0));
        assert!(close(chance_for_squad(10.0, 9), chance_for_squad(10.0, 4)));
    }
}
