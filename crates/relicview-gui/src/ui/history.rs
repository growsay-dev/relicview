//! Back and forward, like in a web browser.
//!
//! The app doesn't announce moves: every frame it reports where it is (a [`Location`]),
//! and [`History`] notices when that changes. So every way of getting somewhere (the
//! sidebar, a link, a list, a sub-tab) is remembered without any page knowing about it.

use std::collections::VecDeque;

use relicview_core::ArsenalKind;

/// A place in the app that Back and Forward can return to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    /// An Arsenal tab (Warframes, Primary, ...), with the Prime selected in it.
    Arsenal {
        tab: ArsenalKind,
        selected: Option<String>,
    },
    /// Relics, with the selected relic.
    Relics(Option<String>),
    /// A Game state sub-tab.
    GameState(crate::ui::game_state::GameStateTab),
    Search,
    /// Wiki → Mission rotations.
    WikiRotations,
    /// Wiki → Resources, with the selected resource.
    WikiResources(Option<String>),
    Settings,
}

impl Location {
    /// Whether `self` is the same list as `other` with nothing selected yet. Picking the
    /// first item of a list isn't a step worth going back to, so it replaces the
    /// empty-list place instead of adding one.
    fn is_unselected_version_of(&self, other: &Location) -> bool {
        use Location::*;
        match (self, other) {
            (
                Arsenal {
                    tab,
                    selected: None,
                },
                Arsenal {
                    tab: other_tab,
                    selected: Some(_),
                },
            ) => tab == other_tab,
            (Relics(None), Relics(Some(_))) => true,
            (WikiResources(None), WikiResources(Some(_))) => true,
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct History {
    /// Places Back returns to, oldest first.
    back: VecDeque<Location>,
    /// Places Forward returns to (the ones Back left), most recent last.
    forward: Vec<Location>,
    /// Where the app is now. `None` until the first frame reports it.
    current: Option<Location>,
}

impl History {
    /// Report where the app is this frame. Moving somewhere new is a step: the old place
    /// goes on the Back list, and the Forward list is dropped, as in a browser.
    /// `max_size` is how many places Back can return to.
    pub fn observe(&mut self, now: Location, max_size: usize) {
        if let Some(previous) = self.current.replace(now.clone())
            && previous != now
            && !previous.is_unselected_version_of(&now)
        {
            self.back.push_back(previous);
            self.forward.clear();
        }
        self.limit_to(max_size);
    }

    /// Step back. Returns the place to show, or `None` if there's nothing to go back to.
    pub fn back(&mut self) -> Option<Location> {
        let target = self.back.pop_back()?;
        if let Some(current) = self.current.replace(target.clone()) {
            self.forward.push(current);
        }
        Some(target)
    }

    /// Step forward again after going back. Returns the place to show, if any.
    pub fn forward(&mut self) -> Option<Location> {
        let target = self.forward.pop()?;
        if let Some(current) = self.current.replace(target.clone()) {
            self.back.push_back(current);
        }
        Some(target)
    }

    /// After going back or forward, record where the app actually ended up, without
    /// making it a step. (It can differ from the target: e.g. going back to a list with
    /// nothing selected keeps the current selection.)
    pub fn arrived(&mut self, actual: Location) {
        self.current = Some(actual);
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// Forget the oldest places beyond `max_size` (e.g. after the setting is lowered).
    fn limit_to(&mut self, max_size: usize) {
        while self.back.len() > max_size {
            self.back.pop_front();
        }
        self.forward.truncate(max_size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relic(name: &str) -> Location {
        Location::Relics(Some(name.to_owned()))
    }

    fn arsenal(tab: ArsenalKind, selected: Option<&str>) -> Location {
        Location::Arsenal {
            tab,
            selected: selected.map(str::to_owned),
        }
    }

    #[test]
    fn each_arsenal_tab_is_its_own_place() {
        let mut h = History::default();
        h.observe(arsenal(ArsenalKind::Warframe, Some("Volt Prime")), 50);
        h.observe(arsenal(ArsenalKind::Melee, None), 50);
        // Picking the tab's first weapon replaces the empty tab...
        h.observe(arsenal(ArsenalKind::Melee, Some("Bo Prime")), 50);
        // ...but a different tab's empty list is not the same list.
        h.observe(arsenal(ArsenalKind::Primary, None), 50);
        h.observe(arsenal(ArsenalKind::Melee, Some("Fang Prime")), 50);
        assert_eq!(h.back(), Some(arsenal(ArsenalKind::Primary, None)));
        assert_eq!(
            h.back(),
            Some(arsenal(ArsenalKind::Melee, Some("Bo Prime")))
        );
        assert_eq!(
            h.back(),
            Some(arsenal(ArsenalKind::Warframe, Some("Volt Prime")))
        );
        assert!(!h.can_go_back());
    }

    #[test]
    fn back_and_forward_retrace_the_steps() {
        let mut h = History::default();
        for place in [Location::Search, relic("Axi A6 Relic"), Location::Settings] {
            h.observe(place, 50);
        }
        assert_eq!(h.back(), Some(relic("Axi A6 Relic")));
        h.arrived(relic("Axi A6 Relic"));
        assert_eq!(h.back(), Some(Location::Search));
        assert!(!h.can_go_back());
        assert_eq!(h.forward(), Some(relic("Axi A6 Relic")));
        assert_eq!(h.forward(), Some(Location::Settings));
        assert!(!h.can_go_forward());
    }

    #[test]
    fn a_new_step_drops_the_forward_places() {
        let mut h = History::default();
        h.observe(Location::Search, 50);
        h.observe(Location::Settings, 50);
        h.back();
        h.arrived(Location::Search);
        h.observe(Location::WikiRotations, 50);
        assert!(!h.can_go_forward());
        assert_eq!(h.back(), Some(Location::Search));
    }

    #[test]
    fn staying_put_or_picking_a_first_item_is_not_a_step() {
        let mut h = History::default();
        h.observe(Location::Search, 50);
        h.observe(Location::Search, 50);
        h.observe(Location::Relics(None), 50);
        h.observe(relic("Lith G1 Relic"), 50);
        assert_eq!(
            h.back(),
            Some(Location::Search),
            "Relics(None) was replaced"
        );
        assert!(!h.can_go_back());
    }

    #[test]
    fn keeps_at_most_max_size_places() {
        let mut h = History::default();
        for i in 0..10 {
            h.observe(relic(&format!("Lith A{i} Relic")), 3);
        }
        let mut steps = 0;
        while h.back().is_some() {
            steps += 1;
        }
        assert_eq!(steps, 3);
    }
}
