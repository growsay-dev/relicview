//! Debug builds only: `RELICVIEW_SCREENSHOT=out.ppm` captures the app's own window once
//! it has finished loading, writes it as a PPM image and quits. Handy for checking layout
//! without capturing the rest of the desktop. `RELICVIEW_SCREENSHOT_PAGE` (`relics`,
//! `search`, `wiki`, `resources`, `primary`, `secondary`, `melee` or `settings`) picks the
//! page. `RELICVIEW_SCREENSHOT_SCROLL=x,y,lines`
//! scrolls the mouse wheel over point (x, y) before capturing (positive lines scroll down;
//! 0 just hovers there).

use std::path::PathBuf;

use eframe::egui;

pub struct ScreenshotJob {
    path: PathBuf,
    pub page: Option<String>,
    requested: bool,
    settle_frames: u32,
    /// (x, y, lines still to scroll)
    scroll: Option<(f32, f32, f32)>,
    /// When scrolling finished: hovering waits a moment so tooltips can appear.
    scrolled_at: Option<std::time::Instant>,
    pointer_placed: bool,
}

impl ScreenshotJob {
    pub fn from_env() -> Option<Self> {
        if !cfg!(debug_assertions) {
            return None;
        }
        Some(Self {
            path: std::env::var_os("RELICVIEW_SCREENSHOT")?.into(),
            page: std::env::var("RELICVIEW_SCREENSHOT_PAGE").ok(),
            requested: false,
            settle_frames: 10,
            scroll: std::env::var("RELICVIEW_SCREENSHOT_SCROLL")
                .ok()
                .and_then(|v| {
                    let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                    (n.len() == 3).then(|| (n[0], n[1], n[2]))
                }),
            scrolled_at: None,
            pointer_placed: false,
        })
    }

    /// Feed the scripted mouse-wheel scrolling, a line per frame, once the page is ready.
    pub fn raw_input(&mut self, raw: &mut egui::RawInput, ready: bool) {
        let Some((x, y, lines)) = &mut self.scroll else {
            return;
        };
        // The real mouse is elsewhere: drop its moves (and "left the window"), which would
        // otherwise override the scripted pointer.
        raw.events
            .retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone));
        if !ready {
            return;
        }
        // Move the pointer once: egui restarts its tooltip delay on every move.
        if !self.pointer_placed {
            raw.events
                .push(egui::Event::PointerMoved(egui::pos2(*x, *y)));
            self.pointer_placed = true;
        }
        if *lines == 0.0 {
            // Done scrolling: from now on, wait for tooltips to appear.
            self.scrolled_at.get_or_insert_with(std::time::Instant::now);
            return;
        }
        let step = lines.signum();
        *lines -= step;
        raw.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -step),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        self.settle_frames = self.settle_frames.max(30);
    }

    /// Still scrolling, or hovering until tooltips have had time to show.
    fn scrolling(&self) -> bool {
        match (self.scroll, self.scrolled_at) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(_), Some(t)) => t.elapsed() < std::time::Duration::from_millis(1500),
        }
    }

    /// Call every frame; `ready` once the content to capture is on screen.
    pub fn tick(&mut self, ctx: &egui::Context, ready: bool) {
        if self.requested || !ready || self.scrolling() {
            ctx.request_repaint();
            return;
        }
        // A few extra frames so layout and fonts settle.
        if self.settle_frames > 0 {
            self.settle_frames -= 1;
            ctx.request_repaint();
            return;
        }
        self.requested = true;
        let (path, ctx2) = (self.path.clone(), ctx.clone());
        ctx.request_screenshot(move |image| {
            let [w, h] = [image.width(), image.height()];
            let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
            for p in image.pixels() {
                out.extend_from_slice(&[p.r(), p.g(), p.b()]);
            }
            if let Err(e) = std::fs::write(&path, out) {
                tracing::error!("screenshot: {e}");
            }
            ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
        });
        ctx.request_repaint();
    }
}
