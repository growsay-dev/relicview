//! Debug builds only: `RELICVIEW_SCREENSHOT=out.ppm` captures the app's own window once
//! it has finished loading, writes it as a PPM image and quits. Handy for checking layout
//! without capturing the rest of the desktop. `RELICVIEW_SCREENSHOT_PAGE=settings|search`
//! picks the page.

use std::path::PathBuf;

use eframe::egui;

pub struct ScreenshotJob {
    path: PathBuf,
    pub page: Option<String>,
    requested: bool,
    settle_frames: u32,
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
        })
    }

    /// Call every frame; `ready` once the content to capture is on screen.
    pub fn tick(&mut self, ctx: &egui::Context, ready: bool) {
        if self.requested || !ready {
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
