// On Windows, build release GUIs for the "windows" subsystem so no console window opens
// behind the app. Debug builds keep the console so logs stay visible while developing.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cli;
mod ui;

use anyhow::Result;
use clap::Parser;
use relicview_core::update::Updater;
use relicview_core::{AppConfig, AppDirs, RelicService, logging};

use cli::GuiArgs;

/// Wayland app_id / X11 WM_CLASS. Window managers (and the KWin window-memory script)
/// identify the window by this, so it must never change. Matches the .desktop file name.
const APP_ID: &str = "relicview";
/// Keep the title fixed too: window-memory also matches saved slots by title.
const WINDOW_TITLE: &str = "RelicView";

fn main() -> Result<()> {
    let args = GuiArgs::parse();
    let dirs = AppDirs::new()?;
    let cfg = AppConfig::extract(args.apply(args.config.figment(&dirs)?))?;
    logging::init(&cfg.log.filter);
    tracing::info!("config file: {}", dirs.config_file().display());

    // The GUI must own the main thread, so async work runs on a separate tokio runtime.
    let rt = tokio::runtime::Runtime::new()?;
    let service = rt.block_on(RelicService::open(&cfg, &dirs))?;
    let updater = Updater::new(&cfg.update, &dirs)?;

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_app_id(APP_ID)
        .with_title(WINDOW_TITLE)
        .with_inner_size([cfg.ui.window_width, cfg.ui.window_height])
        .with_maximized(cfg.ui.maximized)
        // Title-bar/taskbar icon on Windows and X11. Wayland takes the icon from the
        // .desktop file instead.
        .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(
            "../../../assets/icon-256.png"
        ))?);
    if let (Some(x), Some(y)) = (cfg.ui.window_x, cfg.ui.window_y) {
        viewport = viewport.with_position([x, y]);
    }
    // eframe's own window-state persistence is deliberately not enabled (it needs the
    // `persistence` feature), so it can't fight an external tool restoring the geometry.
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let handle = rt.handle().clone();
    let launch = ui::Launch {
        prime: args.warframe.clone().or_else(|| args.weapon.clone()),
        relic: args.relic.clone(),
        resource: args.resource.clone(),
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |cc| {
            Ok(Box::new(ui::RelicViewApp::new(
                handle,
                cc.egui_ctx.clone(),
                service,
                updater,
                launch,
            )))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
