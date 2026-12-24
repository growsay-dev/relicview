//! Expandable sections, like "Relics (6)" on Arsenal pages, "Where to farm" on relic
//! pages and the Game state sections. Each section remembers whether the user left it
//! open or closed, across restarts. Sections the user hasn't touched start the way
//! Settings → Layout says (or, for a few lists, closed), and "Reset sections" there
//! forgets every remembered state.
//!
//! The remembered states are loaded from the database at startup and kept in memory
//! (egui's per-frame data), so drawing never waits for the database. A click is saved
//! in the background: [`take_writes`] hands the app the changes to save each frame.
//! Only sections that differ from how they start are saved.

use std::collections::BTreeMap;
use std::fmt::Debug;

use eframe::egui::{self, Id, WidgetText};
use relicview_core::Preferences;

/// How a section starts when the user hasn't opened or closed it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    /// As Settings → Layout says (most sections).
    AsSetting,
    /// Closed whatever the setting, for long lists of details (e.g. each bounty's
    /// rewards).
    Closed,
}

/// A change to save to the database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    /// Save the section `key` as open (`Some(true)`), closed (`Some(false)`), or forget it
    /// (`None`: it's back to how it starts).
    Set { key: String, open: Option<bool> },
    /// Forget every section.
    ClearAll,
}

/// Everything this module keeps between frames.
#[derive(Clone, Default)]
struct Memory {
    start_open: bool,
    /// Section key → open, for sections that differ from how they start.
    remembered: BTreeMap<String, bool>,
    /// Changes not yet handed to the app for saving.
    unsaved: Vec<Write>,
}

fn memory_id() -> Id {
    Id::unique("relicview_sections")
}

fn with_memory<R>(ctx: &egui::Context, f: impl FnOnce(&mut Memory) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_insert_with(memory_id(), Memory::default)))
}

/// Make the Layout setting available to the sections. Call once per frame, before
/// drawing.
pub fn apply(ctx: &egui::Context, prefs: &Preferences) {
    with_memory(ctx, |m| m.start_open = prefs.sections_start_open);
}

/// The states loaded from the database at startup. Sections clicked before they arrived
/// keep the click.
pub fn load(ctx: &egui::Context, saved: BTreeMap<String, bool>) {
    with_memory(ctx, |m| {
        let clicked_already = std::mem::take(&mut m.remembered);
        m.remembered = saved;
        m.remembered.extend(clicked_already);
    });
}

/// Forget every remembered state: all sections go back to how they start.
pub fn reset_all(ctx: &egui::Context) {
    with_memory(ctx, |m| {
        m.remembered.clear();
        m.unsaved.clear();
        m.unsaved.push(Write::ClearAll);
    });
}

/// The changes to save since the last call. The app calls this once per frame.
pub fn take_writes(ctx: &egui::Context) -> Vec<Write> {
    with_memory(ctx, |m| std::mem::take(&mut m.unsaved))
}

/// The key a section is saved under: its id written out, e.g.
/// `("relics", "Volt Prime Neuroptics Blueprint")`.
fn key_of(id: &impl Debug) -> String {
    format!("{id:?}")
}

/// Whether section `key` should be open this frame, and whether it starts open.
fn wanted(ctx: &egui::Context, key: &str, start: Start) -> (bool, bool) {
    with_memory(ctx, |m| {
        let starts_open = match start {
            Start::AsSetting => m.start_open,
            Start::Closed => false,
        };
        let open = m.remembered.get(key).copied().unwrap_or(starts_open);
        (open, starts_open)
    })
}

/// The user opened or closed section `key`: remember it, unless it's back to how it
/// starts.
fn remember(ctx: &egui::Context, key: String, open: bool, starts_open: bool) {
    with_memory(ctx, |m| {
        let saved = if open == starts_open {
            m.remembered.remove(&key);
            None
        } else {
            m.remembered.insert(key.clone(), open);
            Some(open)
        };
        m.unsaved.push(Write::Set { key, open: saved });
    });
}

/// An expandable section titled `title`. `id` must be unique on the page and stay the
/// same between runs (it's what the state is saved under).
pub fn expandable(
    _ui: &egui::Ui,
    title: impl Into<WidgetText>,
    id: impl std::hash::Hash + Debug,
) -> Expandable {
    Expandable {
        title: title.into(),
        key: key_of(&id),
        start: Start::AsSetting,
    }
}

/// A section from [`expandable`], ready to show.
pub struct Expandable {
    title: WidgetText,
    key: String,
    start: Start,
}

impl Expandable {
    /// How it starts before the user opens or closes it.
    pub fn starts(mut self, start: Start) -> Self {
        self.start = start;
        self
    }

    pub fn show<R>(
        self,
        ui: &mut egui::Ui,
        body: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::CollapsingResponse<R> {
        let (open, starts_open) = wanted(ui.ctx(), &self.key, self.start);
        // `open` makes egui show the remembered state; a click still flips it for this
        // frame, and is remembered for the next.
        let response = egui::CollapsingHeader::new(self.title)
            .id_salt(("section", &self.key))
            .default_open(open)
            .open(Some(open))
            .show(ui, body);
        if response.header_response.clicked() {
            remember(ui.ctx(), self.key, !open, starts_open);
        }
        response
    }
}

/// An expandable section with a header of its own (e.g. a big title and a note): the
/// arrow or a click on the title opens and closes it. `header` draws the header and
/// returns the title's response.
pub fn with_header(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + Debug,
    start: Start,
    header: impl FnOnce(&mut egui::Ui) -> egui::Response,
    body: impl FnOnce(&mut egui::Ui),
) {
    let key = key_of(&id);
    let (open, starts_open) = wanted(ui.ctx(), &key, start);
    let egui_id = ui.make_persistent_id(("section", &key));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), egui_id, open);
    state.set_open(open);
    let (arrow, title, _) = state.show_header(ui, header).body(|ui| body(ui));
    if arrow.clicked() || title.inner.clicked() {
        remember(ui.ctx(), key, !open, starts_open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_from_the_start_are_saved() {
        let ctx = egui::Context::default();
        with_memory(&ctx, |m| m.start_open = true);
        remember(&ctx, "a".to_owned(), false, true);
        remember(&ctx, "b".to_owned(), true, false);
        assert_eq!(wanted(&ctx, "a", Start::AsSetting), (false, true));
        assert_eq!(wanted(&ctx, "b", Start::Closed), (true, false));
        // Opening "a" again puts it back to how it starts: forgotten.
        remember(&ctx, "a".to_owned(), true, true);
        let writes = take_writes(&ctx);
        assert_eq!(
            writes.last(),
            Some(&Write::Set {
                key: "a".to_owned(),
                open: None
            })
        );
        assert!(
            take_writes(&ctx).is_empty(),
            "each change is handed over once"
        );
        reset_all(&ctx);
        assert_eq!(wanted(&ctx, "b", Start::Closed), (false, false));
        assert_eq!(take_writes(&ctx), [Write::ClearAll]);
    }

    #[test]
    fn loading_keeps_clicks_made_before_the_states_arrived() {
        let ctx = egui::Context::default();
        remember(&ctx, "a".to_owned(), true, false);
        load(
            &ctx,
            BTreeMap::from([("a".to_owned(), false), ("b".to_owned(), true)]),
        );
        assert!(wanted(&ctx, "a", Start::Closed).0);
        assert!(wanted(&ctx, "b", Start::Closed).0);
    }
}
