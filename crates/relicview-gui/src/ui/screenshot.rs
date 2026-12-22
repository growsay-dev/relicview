//! Debug builds only: `RELICVIEW_SCREENSHOT=out.ppm` captures the app's own window once
//! it has finished loading, writes it as a PPM image and quits. Handy for checking layout
//! without capturing the rest of the desktop. `RELICVIEW_SCREENSHOT_PAGE=settings|search`
//! picks the page. `RELICVIEW_SCREENSHOT_SCROLL=x,y,lines` scrolls the mouse wheel over
//! point (x, y) before capturing (positive lines scroll down).

use std::path::PathBuf;

use eframe::egui;

pub struct ScreenshotJob {
    path: PathBuf,
    pub page: Option<String>,
    requested: bool,
    settle_frames: u32,
    /// (x, y, lines still to scroll)
    scroll: Option<(f32, f32, f32)>,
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
        })
    }

    /// Feed the scripted mouse-wheel scrolling, a line per frame, once the page is ready.
    pub fn raw_input(&mut self, raw: &mut egui::RawInput, ready: bool) {
        let Some((x, y, lines)) = &mut self.scroll else {
            return;
        };
        let pos = egui::pos2(*x, *y);
        raw.events.push(egui::Event::PointerMoved(pos));
        if !ready || *lines == 0.0 {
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

    fn scrolling(&self) -> bool {
        self.scroll.is_some_and(|(_, _, l)| l != 0.0)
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
