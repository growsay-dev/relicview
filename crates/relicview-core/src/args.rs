//! Command-line arguments every binary shares. Front ends embed this with
//! `#[command(flatten)]` and add their own flags.

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use figment::Figment;

use crate::config::{AppConfig, AppDirs};

#[derive(Debug, Default, Clone, Args)]
pub struct ConfigArgs {
    /// Use this config file instead of the per-user config.toml.
    #[arg(long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Override any config key, e.g. --set api.timeout_secs=30. Repeatable.
    #[arg(long = "set", global = true, value_name = "KEY=VALUE", value_parser = parse_key_value)]
    pub overrides: Vec<(String, String)>,
}

impl ConfigArgs {
    /// All config layers up to and including `--set`. Callers may merge more on top,
    /// then call [`AppConfig::extract`].
    pub fn figment(&self, dirs: &AppDirs) -> Result<Figment> {
        let figment = AppConfig::figment(dirs, self.config.as_deref())?;
        Ok(AppConfig::with_overrides(figment, &self.overrides))
    }

    /// Shortcut when the front end has no flags of its own.
    pub fn load(&self, dirs: &AppDirs) -> Result<AppConfig> {
        AppConfig::extract(self.figment(dirs)?)
    }
}

fn parse_key_value(s: &str) -> Result<(String, String), String> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| format!("expected KEY=VALUE, got `{s}`"))?;
    let k = k.trim();
    if k.is_empty() {
        return Err("key must not be empty".into());
    }
    Ok((k.to_owned(), v.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_value_parsing() {
        assert_eq!(parse_key_value("a.b=1"), Ok(("a.b".into(), "1".into())));
        assert_eq!(parse_key_value("a=x=y"), Ok(("a".into(), "x=y".into())));
        assert!(parse_key_value("novalue").is_err());
        assert!(parse_key_value("=1").is_err());
    }
}
