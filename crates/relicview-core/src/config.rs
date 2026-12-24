//! Application settings, loaded once at startup in layers (later layers win):
//! built-in `config/default.toml` → user `config.toml` → `RELICVIEW_*` env vars
//! → `--set key=value` → front-end specific flags (e.g. the GUI's `--width`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use directories::ProjectDirs;
use figment::Figment;
use figment::providers::{Env, Format, Serialized, Toml};
use figment::value::Value;
use serde::Deserialize;

use crate::update::InstallKind;

/// Embedded at compile time, so a packaged binary always has every default.
const DEFAULTS: &str = include_str!("../config/default.toml");

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub api: ApiConfig,
    pub db: DbConfig,
    pub ui: UiConfig,
    pub log: LogConfig,
    pub update: UpdateConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiConfig {
    pub base_url: String,
    pub timeout_secs: u64,
    pub drops_base_url: String,
    pub download_timeout_secs: u64,
    pub resurgence_path: String,
    pub world_state_path: String,
    pub warframes_path: String,
    pub items_path: String,
    pub images_base_url: String,
    pub public_export_index_url: String,
    pub public_export_base_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DbConfig {
    pub file_name: String,
    pub max_connections: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UiConfig {
    pub window_width: f32,
    pub window_height: f32,
    /// Initial position; `None` lets the window manager decide. Ignored on Wayland.
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    #[serde(default)]
    pub maximized: bool,
}

/// Where app updates come from (see [`crate::update`]).
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateConfig {
    /// GitHub's "latest release" API address for the project.
    pub latest_release_url: String,
    /// Release files are only downloaded from addresses starting with this.
    pub download_url_prefix: String,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LogConfig {
    pub filter: String,
}

/// Where settings and data are kept.
pub struct AppDirs {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl AppDirs {
    /// The portable Windows zip keeps everything next to its .exe files, in `config` and
    /// `data` folders. Everything else (the installers, Linux, development builds) uses the
    /// per-user folders: `%APPDATA%\relicview` on Windows, `~/.config/relicview` and
    /// `~/.local/share/relicview` on Linux.
    pub fn new() -> Result<Self> {
        let per_user = Self::per_user()?;
        if let InstallKind::WindowsPortable { folder } = InstallKind::detect()
            && let Some(portable) = Self::portable(&folder, &per_user)
        {
            return Ok(portable);
        }
        Ok(per_user)
    }

    fn per_user() -> Result<Self> {
        let dirs = ProjectDirs::from("", "", "relicview").context("no home directory found")?;
        Ok(Self {
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_dir().to_path_buf(),
        })
    }

    /// The portable folders inside `folder`. The first time, settings and data are copied
    /// in from the per-user folders, where versions before 0.3.2 of the zip kept them (they
    /// stay there too, for an installed copy). `None` when `folder` can't be written to,
    /// e.g. the zip was unpacked into Program Files: the per-user folders are used then.
    fn portable(folder: &Path, per_user: &AppDirs) -> Option<Self> {
        let dirs = Self {
            config_dir: folder.join("config"),
            data_dir: folder.join("data"),
        };
        let first_run = !dirs.config_dir.exists() && !dirs.data_dir.exists();
        std::fs::create_dir_all(&dirs.config_dir).ok()?;
        std::fs::create_dir_all(&dirs.data_dir).ok()?;
        if first_run {
            // Best effort: if copying fails, the portable copy starts with default settings
            // and downloads the data again.
            let _ = copy_folder(&per_user.config_dir, &dirs.config_dir);
            let _ = copy_folder(&per_user.data_dir, &dirs.data_dir);
        }
        Some(dirs)
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }
}

/// Copy `from`'s files and subfolders into `to`, if `from` exists. Leftover update
/// downloads aren't copied.
fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            if entry.file_name() != "updates" {
                copy_folder(&entry.path(), &target)?;
            }
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

impl AppConfig {
    /// Load with no command-line overrides.
    pub fn load(dirs: &AppDirs) -> Result<Self> {
        Self::extract(Self::figment(dirs, None)?)
    }

    /// The file, env-var and built-in layers. `explicit_file` replaces the per-user
    /// config.toml and, unlike it, must exist.
    pub fn figment(dirs: &AppDirs, explicit_file: Option<&Path>) -> Result<Figment> {
        let user_file = match explicit_file {
            Some(path) => {
                anyhow::ensure!(path.is_file(), "config file not found: {}", path.display());
                path.to_path_buf()
            }
            None => dirs.config_file(), // silently skipped if missing
        };
        Ok(Self::base_figment(&user_file))
    }

    /// Only the built-in defaults: handy in tests.
    pub fn defaults_figment() -> Figment {
        Figment::new().merge(Toml::string(DEFAULTS))
    }

    fn base_figment(user_file: &Path) -> Figment {
        Self::defaults_figment()
            .merge(Toml::file(user_file))
            .merge(Env::prefixed("RELICVIEW_").split("__"))
    }

    /// Apply `key=value` overrides. Values are typed like env vars:
    /// "30" is an integer, "true" a bool, anything else a string.
    pub fn with_overrides(mut figment: Figment, overrides: &[(String, String)]) -> Figment {
        for (key, raw) in overrides {
            let value: Value = raw.parse().expect("Value parsing is infallible");
            figment = figment.merge(Serialized::default(key, value));
        }
        figment
    }

    pub fn extract(figment: Figment) -> Result<Self> {
        figment.extract().context("invalid configuration")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_parse() {
        let cfg = AppConfig::extract(AppConfig::defaults_figment()).unwrap();
        assert_eq!(cfg.api.base_url, "https://api.warframestat.us");
    }

    #[test]
    fn portable_folders_copy_existing_settings_once() {
        let root = std::env::temp_dir().join(format!("relicview-portable-{}", std::process::id()));
        let per_user = AppDirs {
            config_dir: root.join("appdata/config"),
            data_dir: root.join("appdata/data"),
        };
        std::fs::create_dir_all(per_user.data_dir.join("images")).unwrap();
        std::fs::create_dir_all(per_user.data_dir.join("updates")).unwrap();
        std::fs::create_dir_all(&per_user.config_dir).unwrap();
        std::fs::write(per_user.config_dir.join("config.toml"), "old").unwrap();
        std::fs::write(per_user.data_dir.join("relicview.db"), "db").unwrap();
        std::fs::write(per_user.data_dir.join("images/VoltPrime.png"), "png").unwrap();

        let zip_folder = root.join("RelicView-0.3.2");
        let dirs = AppDirs::portable(&zip_folder, &per_user).unwrap();
        assert_eq!(dirs.config_file(), zip_folder.join("config/config.toml"));
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        assert_eq!(read(dirs.config_file()), "old");
        assert_eq!(read(dirs.data_dir.join("relicview.db")), "db");
        assert_eq!(read(dirs.data_dir.join("images/VoltPrime.png")), "png");
        assert!(
            !dirs.data_dir.join("updates").exists(),
            "update downloads stay behind"
        );

        // Later runs keep the portable copy's own settings.
        std::fs::write(dirs.config_file(), "portable").unwrap();
        let again = AppDirs::portable(&zip_folder, &per_user).unwrap();
        assert_eq!(read(again.config_file()), "portable");

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    #[allow(clippy::result_large_err)] // figment::Error is large; fine in a test
    fn layers_override_in_order() {
        figment::Jail::expect_with(|jail| {
            jail.create_file("config.toml", "[api]\ntimeout_secs = 99\n")?;
            jail.set_env("RELICVIEW_DB__MAX_CONNECTIONS", "2");
            jail.set_env("RELICVIEW_DB__FILE_NAME", "env.db");
            let base = AppConfig::base_figment(&jail.directory().join("config.toml"));
            let overrides = [("db.file_name".to_string(), "cli.db".to_string())];
            let cfg: AppConfig = AppConfig::with_overrides(base, &overrides).extract()?;
            assert_eq!(cfg.api.timeout_secs, 99); // from user file
            assert_eq!(cfg.db.max_connections, 2); // from env
            assert_eq!(cfg.db.file_name, "cli.db"); // --set beats env
            assert_eq!(cfg.ui.window_height, 600.0); // untouched default
            Ok(())
        });
    }
}
