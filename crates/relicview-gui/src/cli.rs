//! GUI command-line flags: the shared config flags plus window geometry.

use clap::Parser;
use figment::Figment;
use figment::providers::Serialized;
use relicview_core::args::ConfigArgs;

#[derive(Debug, Default, Parser)]
#[command(
    name = "relicview",
    version,
    about = "Browse Warframe relic and drop data"
)]
pub struct GuiArgs {
    #[command(flatten)]
    pub config: ConfigArgs,

    /// Window width in logical pixels.
    #[arg(long)]
    pub width: Option<f32>,

    /// Window height in logical pixels.
    #[arg(long)]
    pub height: Option<f32>,

    /// Window x position. Ignored on Wayland, where the compositor places windows.
    #[arg(long, requires = "y", allow_negative_numbers = true)]
    pub x: Option<f32>,

    /// Window y position. Ignored on Wayland, where the compositor places windows.
    #[arg(long, requires = "x", allow_negative_numbers = true)]
    pub y: Option<f32>,

    /// Start maximized.
    #[arg(long)]
    pub maximized: bool,

    /// Open with this Prime warframe selected, e.g. --warframe Volt.
    #[arg(long, value_name = "NAME", conflicts_with = "weapon")]
    pub warframe: Option<String>,

    /// Open with this Prime weapon selected, e.g. --weapon Braton.
    #[arg(long, value_name = "NAME")]
    pub weapon: Option<String>,

    /// Open with this relic selected, e.g. --relic "Axi A6".
    #[arg(long, value_name = "NAME")]
    pub relic: Option<String>,

    /// Open the Wiki's Resources tab with this resource selected, e.g. --resource neurodes.
    #[arg(long, value_name = "NAME")]
    pub resource: Option<String>,
}

impl GuiArgs {
    /// Merge the window flags that were given over `figment` (they beat `--set`).
    pub fn apply(&self, mut figment: Figment) -> Figment {
        let floats = [
            ("ui.window_width", self.width),
            ("ui.window_height", self.height),
            ("ui.window_x", self.x),
            ("ui.window_y", self.y),
        ];
        for (key, value) in floats {
            if let Some(v) = value {
                figment = figment.merge(Serialized::default(key, v));
            }
        }
        if self.maximized {
            figment = figment.merge(Serialized::default("ui.maximized", true));
        }
        figment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use relicview_core::AppConfig;

    #[test]
    fn parses_flags() {
        let args = GuiArgs::try_parse_from([
            "relicview",
            "--width",
            "1200",
            "--x",
            "-10",
            "--y",
            "20",
            "--set",
            "api.timeout_secs=5",
        ])
        .unwrap();
        assert_eq!(args.width, Some(1200.0));
        assert_eq!(args.x, Some(-10.0));
        assert_eq!(
            args.config.overrides,
            vec![("api.timeout_secs".into(), "5".into())]
        );
    }

    #[test]
    fn x_without_y_is_rejected() {
        assert!(GuiArgs::try_parse_from(["relicview", "--x", "10"]).is_err());
    }

    #[test]
    fn width_flag_beats_set() {
        let args = GuiArgs::try_parse_from([
            "relicview",
            "--set",
            "ui.window_width=300",
            "--width",
            "1200",
        ])
        .unwrap();
        let fig = AppConfig::with_overrides(AppConfig::defaults_figment(), &args.config.overrides);
        assert_eq!(
            AppConfig::extract(fig.clone()).unwrap().ui.window_width,
            300.0
        );
        assert_eq!(
            AppConfig::extract(args.apply(fig)).unwrap().ui.window_width,
            1200.0
        );
    }
}
