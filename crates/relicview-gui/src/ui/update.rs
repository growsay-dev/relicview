//! App updates: the startup check, the "new version" dialog and the Settings status line.
//!
//! The downloading and installing is in [`relicview_core::update`]; this only decides when
//! to do it and shows what's happening.

use eframe::egui;
use relicview_core::update::{CURRENT_VERSION, Release, Restart, Version};

use super::tasks::Tasks;

/// Where the update check is.
#[derive(Default)]
pub enum UpdateState {
    /// Not checked (yet, or "Check for updates at startup" is off).
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A newer release exists. Shown in a dialog until the user closes it.
    Available(Release),
    /// Downloading and installing; the app restarts when it's done.
    Installing(Version),
    Failed(String),
}

/// Who started a check. A click always asks before installing; the startup check asks
/// unless "Ask before installing" is off.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckTrigger {
    Startup { ask_first: bool },
    Button,
}

#[derive(Default)]
pub struct Updates {
    pub state: UpdateState,
    /// The "new version" dialog is showing.
    dialog_open: bool,
}

impl Updates {
    pub fn check(&mut self, tasks: &Tasks, trigger: CheckTrigger) {
        if matches!(
            self.state,
            UpdateState::Checking | UpdateState::Installing(_)
        ) {
            return;
        }
        self.state = UpdateState::Checking;
        tasks.check_for_update(trigger);
    }

    pub fn on_checked(
        &mut self,
        tasks: &Tasks,
        trigger: CheckTrigger,
        result: anyhow::Result<Option<Release>>,
    ) {
        match result {
            Ok(None) => {
                self.state = match trigger {
                    CheckTrigger::Startup { .. } => UpdateState::Idle,
                    CheckTrigger::Button => UpdateState::UpToDate,
                }
            }
            Ok(Some(release)) => {
                let install_now = trigger == CheckTrigger::Startup { ask_first: false };
                if install_now && tasks.updater.install_kind.can_self_update() {
                    self.install(tasks, release);
                } else {
                    self.state = UpdateState::Available(release);
                }
                self.dialog_open = true;
            }
            Err(e) => {
                tracing::warn!("{e:#}");
                // Being offline at startup isn't worth a warning; a click is answered.
                self.state = match trigger {
                    CheckTrigger::Startup { .. } => UpdateState::Idle,
                    CheckTrigger::Button => UpdateState::Failed(format!("{e:#}")),
                };
            }
        }
    }

    fn install(&mut self, tasks: &Tasks, release: Release) {
        self.state = UpdateState::Installing(release.version);
        self.dialog_open = true;
        tasks.install_update(release);
    }

    /// The update is installed: start the new version (or the Windows installer, which
    /// waits for this one to close) and close this window.
    pub fn on_installed(&mut self, ctx: &egui::Context, result: anyhow::Result<Restart>) {
        match result.and_then(Restart::run) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => {
                tracing::warn!("update failed: {e:#}");
                self.state = UpdateState::Failed(format!("Update failed: {e:#}"));
                self.dialog_open = true;
            }
        }
    }

    /// The status line for Settings.
    pub fn status_text(&self) -> Option<String> {
        match &self.state {
            UpdateState::Idle => None,
            UpdateState::Checking => Some("Checking…".to_owned()),
            UpdateState::UpToDate => Some("You have the latest version.".to_owned()),
            UpdateState::Available(r) => Some(format!("Version {} is available.", r.version)),
            UpdateState::Installing(v) => Some(format!("Installing version {v}…")),
            UpdateState::Failed(e) => Some(e.clone()),
        }
    }

    pub fn busy(&self) -> bool {
        matches!(
            self.state,
            UpdateState::Checking | UpdateState::Installing(_)
        )
    }

    /// Draw the dialog, if it's open.
    pub fn dialog(&mut self, ui: &mut egui::Ui, tasks: &Tasks) {
        if !self.dialog_open {
            return;
        }
        let mut close = false;
        let mut install = None;
        let modal = egui::Modal::new(egui::Id::unique("update_dialog")).show(ui.ctx(), |ui| {
            ui.set_max_width(480.0);
            match &self.state {
                UpdateState::Installing(version) => {
                    ui.heading(format!("Updating to RelicView {version}"));
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Downloading and installing. RelicView restarts when it's done.");
                    });
                    ui.weak("Your settings and downloaded data are kept.");
                }
                UpdateState::Available(release) => {
                    ui.heading(format!("RelicView {} is available", release.version));
                    ui.label(format!("You have version {CURRENT_VERSION}."));
                    release_notes(ui, &release.notes);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if tasks.updater.install_kind.can_self_update() {
                            if ui
                                .button("Update and restart")
                                .on_hover_text(
                                    "Reinstall RelicView with the new version. Your settings \
                                     and downloaded data are kept.",
                                )
                                .clicked()
                            {
                                install = Some(release.clone());
                            }
                        } else {
                            let kind = &tasks.updater.install_kind;
                            ui.weak(kind.manual_update_note().unwrap_or_default());
                        }
                        if ui.button("Open release page").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&release.page_url));
                        }
                        if ui.button("Not now").clicked() {
                            close = true;
                        }
                    });
                }
                UpdateState::Failed(message) => {
                    ui.heading("Couldn't update RelicView");
                    ui.label(message);
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                }
                _ => close = true,
            }
        });
        // Escape or a click outside closes it, except while installing.
        let installing = matches!(self.state, UpdateState::Installing(_));
        if (modal.should_close() && !installing) || close {
            self.dialog_open = false;
        }
        if let Some(release) = install {
            self.install(tasks, release);
        }
    }
}

/// The release description, in a scrolling box. It's Markdown; shown as plain text.
fn release_notes(ui: &mut egui::Ui, notes: &str) {
    // Only the "What's new" part: the rest of the template (downloads, security) is
    // about getting the files by hand.
    let whats_new = notes
        .split("\n## ")
        .find(|section| section.trim_start_matches("## ").starts_with("What's new"))
        .map(|s| s.trim_start_matches("## ").trim_start_matches("What's new"))
        .unwrap_or(notes)
        .trim();
    if whats_new.is_empty() {
        return;
    }
    ui.add_space(8.0);
    ui.strong("What's new");
    egui::ScrollArea::vertical()
        .max_height(240.0)
        .show(ui, |ui| {
            for item in plain_text(whats_new) {
                ui.label(item);
            }
        });
}

/// Markdown release notes as plain paragraphs, one per list item: lines wrapped in the
/// source are joined (the dialog wraps them to its own width), list items get a bullet,
/// and `**bold**` and `` `code` `` markers are dropped.
fn plain_text(markdown: &str) -> Vec<String> {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut continues = false; // the next line belongs to the last paragraph
    for line in markdown.lines() {
        let line = line.trim();
        if line.is_empty() {
            continues = false;
            continue;
        }
        let item = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        let text = line_without_markers(item.unwrap_or(line));
        match paragraphs.last_mut() {
            Some(last) if continues && item.is_none() => {
                last.push(' ');
                last.push_str(&text);
            }
            _ if item.is_some() => paragraphs.push(format!("• {text}")),
            _ => paragraphs.push(text),
        }
        continues = true;
    }
    paragraphs
}

fn line_without_markers(line: &str) -> String {
    line.replace("**", "").replace('`', "")
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn release_notes_become_plain_paragraphs() {
        let notes = "- **Pictures.** Kullervo Prime now shows\r\n  its picture.\r\n\
                     - Run `relicview-cli` again.\r\n\r\nNote: install by\r\nhand once.";
        assert_eq!(
            plain_text(notes),
            [
                "• Pictures. Kullervo Prime now shows its picture.",
                "• Run relicview-cli again.",
                "Note: install by hand once.",
            ]
        );
    }
}
