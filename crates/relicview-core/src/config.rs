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

/// Per-user directories for config and data.
pub struct AppDirs {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl AppDirs {
    pub fn new() -> Result<Self> {
        let dirs = ProjectDirs::from("", "", "relicview").context("no home directory found")?;
        Ok(Self {
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_dir().to_path_buf(),
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }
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
