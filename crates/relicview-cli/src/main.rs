//! `relicview-cli`: query RelicView's data from a terminal or script.
//! Results go to stdout; logs and warnings go to stderr, so piping stays clean.

use std::io::{self, Write};

use anyhow::Result;
use clap::{Parser, Subcommand};
use relicview_core::args::ConfigArgs;
use relicview_core::{
    AppDirs, ChanceSettings, DropEntry, FarmOption, MissionOption, Refinement, RefreshOutcome,
    RelicDetail, RelicService, Source, WarframePlan, logging,
};

#[derive(Debug, Parser)]
#[command(
    name = "relicview-cli",
    version,
    about = "Query Warframe relic and drop data"
)]
struct Cli {
    #[command(flatten)]
    config: ConfigArgs,

    /// Show log output (uses the configured log filter instead of warnings only).
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Search drop tables by relic, item or mission name, e.g. "Axi A6".
    Search {
        query: String,
        /// Use only the local cache; don't call the API.
        #[arg(long)]
        offline: bool,
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Download the latest drop tables if they changed.
    Refresh {
        /// Download even if the local copy is current.
        #[arg(long)]
        force: bool,
    },
    /// List Prime warframes found in the relic tables (vaulted ones marked).
    Warframes {
        /// Only warframes whose parts can all currently be farmed.
        #[arg(long)]
        farmable: bool,
    },
    /// Show the relics for a warframe's parts and the best missions for them.
    Warframe {
        /// Warframe name, e.g. "Volt" or "Volt Prime" (case-insensitive).
        name: String,
        /// Squad size (1-4) for the relic chances; defaults to the saved preference (4).
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=4))]
        players: Option<u8>,
        /// Refinement the relics are opened at: intact, exceptional, flawless or radiant;
        /// defaults to the saved preference (intact).
        #[arg(long)]
        refinement: Option<Refinement>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// List relics (vaulted ones marked).
    Relics {
        /// Only relics that can currently be farmed.
        #[arg(long)]
        farmable: bool,
    },
    /// Show a relic's contents and where to farm it, e.g. `relic "Axi A6"`.
    Relic {
        name: String,
        /// Squad size (1-4) for the chances; defaults to the saved preference (4). Every
        /// refinement is listed, so there's no --refinement here.
        #[arg(long, value_parser = clap::value_parser!(u8).range(1..=4))]
        players: Option<u8>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Show the current Prime Resurgence rotation (Varzia's stock).
    Resurgence {
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Show or change saved preferences.
    Prefs {
        #[command(subcommand)]
        action: Option<PrefsAction>,
    },
    /// Print the config file, data directory and database locations.
    Paths,
}

#[derive(Debug, Subcommand)]
enum PrefsAction {
    /// Show preferences and the mission types you can pick from.
    Show,
    /// Set the preferred mission types, e.g. `prefs set Capture Exterminate`.
    Set { mission_types: Vec<String> },
    /// Clear the preferred mission types.
    Clear,
    /// Set the squad size (1-4) that relic chances are shown for, e.g. `prefs players 4`.
    Players {
        #[arg(value_parser = clap::value_parser!(u8).range(1..=4))]
        count: u8,
    },
    /// Set the refinement that warframe plans use, e.g. `prefs refinement radiant`.
    Refinement { refinement: Refinement },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    match run().await {
        // The reader went away (e.g. `relicview-cli search x | head`): not an error.
        Err(e) if is_broken_pipe(&e) => Ok(()),
        other => other,
    }
}

fn is_broken_pipe(e: &anyhow::Error) -> bool {
    e.chain().any(|c| {
        c.downcast_ref::<io::Error>()
            .is_some_and(|io| io.kind() == io::ErrorKind::BrokenPipe)
            || c.downcast_ref::<serde_json::Error>()
                .and_then(|j| j.io_error_kind())
                .is_some_and(|k| k == io::ErrorKind::BrokenPipe)
    })
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    let dirs = AppDirs::new()?;
    let cfg = cli.config.load(&dirs)?;
    // Quiet by default: the CLI reports problems itself on stderr.
    logging::init(if cli.verbose {
        &cfg.log.filter
    } else {
        "error"
    });

    match cli.command {
        Command::Paths => {
            println!("config file: {}", dirs.config_file().display());
            println!("data dir:    {}", dirs.data_dir.display());
            println!(
                "database:    {}",
                dirs.data_dir.join(&cfg.db.file_name).display()
            );
        }
        Command::Refresh { force } => {
            let service = RelicService::open(&cfg, &dirs).await?;
            match service.refresh_drop_data(force).await? {
                RefreshOutcome::Updated(i) => println!("updated drop data ({})", i.hash),
                RefreshOutcome::UpToDate(i) => println!("drop data is up to date ({})", i.hash),
            }
        }
        Command::Warframes { farmable } => {
            let service = open_with_data(&cfg, &dirs).await?;
            let mut out = io::stdout().lock();
            for w in service.warframe_summaries().await? {
                if w.vaulted() && farmable {
                    continue;
                }
                let tag = if w.vaulted() {
                    format!(
                        "  (vaulted: {}/{} parts farmable)",
                        w.farmable_parts, w.total_parts
                    )
                } else if w.prime_legends {
                    "  (Prime Legends)".to_owned()
                } else {
                    String::new()
                };
                writeln!(out, "{}{tag}", w.name)?;
            }
        }
        Command::Warframe {
            name,
            players,
            refinement,
            json,
        } => {
            let service = open_with_data(&cfg, &dirs).await?;
            let warframe = resolve_warframe(&service, &name).await?;
            let chances = chance_settings(&service, players, refinement).await?;
            let plan = service.warframe_plan(&warframe, Some(chances)).await?;
            let mut out = io::stdout().lock();
            if json {
                serde_json::to_writer_pretty(&mut out, &plan)?;
                writeln!(out)?;
            } else {
                print_plan(&mut out, &plan)?;
            }
        }
        Command::Relics { farmable } => {
            let service = open_with_data(&cfg, &dirs).await?;
            let mut out = io::stdout().lock();
            for r in service.relics().await? {
                if r.vaulted && farmable {
                    continue;
                }
                let tag = if r.vaulted { "  (vaulted)" } else { "" };
                writeln!(out, "{}{tag}", r.name)?;
            }
        }
        Command::Relic {
            name,
            players,
            json,
        } => {
            let service = open_with_data(&cfg, &dirs).await?;
            let relic = resolve_relic(&service, &name).await?;
            let chances = chance_settings(&service, players, None).await?;
            let detail = service.relic_detail(&relic, Some(chances)).await?;
            let mut out = io::stdout().lock();
            if json {
                serde_json::to_writer_pretty(&mut out, &detail)?;
                writeln!(out)?;
            } else {
                print_relic(&mut out, &detail)?;
            }
        }
        Command::Resurgence { json } => {
            let service = open_with_data(&cfg, &dirs).await?;
            let current = service.resurgence().await?;
            let mut out = io::stdout().lock();
            match (json, current) {
                (true, r) => {
                    serde_json::to_writer_pretty(&mut out, &r)?;
                    writeln!(out)?;
                }
                (false, None) => writeln!(out, "no Prime Resurgence rotation is active")?,
                (false, Some(r)) => {
                    let local = |t: jiff::Timestamp| {
                        t.to_zoned_datetime(jiff::tz::TimeZone::system())
                            .strftime("%a %b %-d %Y, %H:%M")
                            .to_string()
                    };
                    writeln!(
                        out,
                        "Prime Resurgence until {} at {}",
                        local(r.expiry),
                        r.location
                    )?;
                    writeln!(out, "warframes: {}", r.warframes.join(", "))?;
                    let relics = if r.relics.is_empty() {
                        "(couldn't look up their names)".to_owned()
                    } else {
                        r.relics.join(", ")
                    };
                    writeln!(out, "relics:    {relics}")?;
                }
            }
        }
        Command::Prefs { action } => {
            let service = RelicService::open(&cfg, &dirs).await?;
            match action.unwrap_or(PrefsAction::Show) {
                PrefsAction::Show => {
                    let prefs = service.preferences().await?;
                    println!(
                        "preferred mission types: {}",
                        join_or_none(&prefs.mission_types)
                    );
                    println!("squad size: {}", prefs.chances.players());
                    println!("refinement: {}", prefs.chances.refinement);
                    let types = service.mission_types().await?;
                    if types.is_empty() {
                        println!("available: (run `refresh` first)");
                    } else {
                        println!("available: {}", types.join(", "));
                    }
                }
                PrefsAction::Set { mission_types } => {
                    let known = service.mission_types().await?;
                    // Only mission types change; the app's other settings are kept.
                    let mut prefs = service.preferences().await?;
                    prefs.mission_types.clear();
                    for t in mission_types {
                        // Accept any capitalization, store the data's spelling.
                        let Some(k) = known.iter().find(|k| k.eq_ignore_ascii_case(&t)) else {
                            anyhow::bail!("unknown mission type `{t}`; see `prefs show`");
                        };
                        prefs.mission_types.insert(k.clone());
                    }
                    service.set_preferences(&prefs).await?;
                    println!(
                        "preferred mission types: {}",
                        join_or_none(&prefs.mission_types)
                    );
                }
                PrefsAction::Clear => {
                    let mut prefs = service.preferences().await?;
                    prefs.mission_types.clear();
                    service.set_preferences(&prefs).await?;
                    println!("preferred mission types cleared");
                }
                PrefsAction::Players { count } => {
                    // Only the squad size changes; the app's other settings are kept.
                    let mut prefs = service.preferences().await?;
                    prefs.chances.squad_size = count;
                    service.set_preferences(&prefs).await?;
                    println!("squad size: {count}");
                }
                PrefsAction::Refinement { refinement } => {
                    // Only the refinement changes; the app's other settings are kept.
                    let mut prefs = service.preferences().await?;
                    prefs.chances.refinement = refinement;
                    service.set_preferences(&prefs).await?;
                    println!("refinement: {refinement}");
                }
            }
        }
        Command::Search {
            query,
            offline,
            json,
        } => {
            let service = RelicService::open(&cfg, &dirs).await?;
            let drops = if offline {
                service.search_cached(&query).await?
            } else {
                let result = service.search(&query).await?;
                if let Source::Cache { reason } = &result.source {
                    eprintln!("warning: API unavailable, showing cached results ({reason})");
                }
                result.drops
            };
            let mut out = io::stdout().lock();
            if json {
                serde_json::to_writer_pretty(&mut out, &drops)?;
                writeln!(out)?;
            } else if drops.is_empty() {
                eprintln!("no results for \"{query}\"");
            } else {
                print_table(&mut out, &drops)?;
            }
        }
    }
    Ok(())
}

/// Open the service, downloading the drop tables first if there are none yet.
async fn open_with_data(cfg: &relicview_core::AppConfig, dirs: &AppDirs) -> Result<RelicService> {
    let service = RelicService::open(cfg, dirs).await?;
    if service.data_info().await?.is_none() {
        eprintln!("downloading drop data (first run)...");
        service.refresh_drop_data(false).await?;
    }
    Ok(service)
}

async fn resolve_warframe(service: &RelicService, name: &str) -> Result<String> {
    let wanted = name.trim().to_lowercase();
    let wanted = wanted.strip_suffix(" prime").unwrap_or(&wanted).to_owned();
    service
        .warframes()
        .await?
        .into_iter()
        .find(|w| w.to_lowercase().strip_suffix(" prime") == Some(wanted.as_str()))
        .ok_or_else(|| {
            anyhow::anyhow!("no Prime warframe named `{name}`; see `relicview-cli warframes`")
        })
}

async fn resolve_relic(service: &RelicService, name: &str) -> Result<String> {
    let norm = |s: &str| {
        let n = s.trim().to_lowercase();
        n.strip_suffix(" relic").unwrap_or(&n).trim().to_owned()
    };
    let wanted = norm(name);
    service
        .relics()
        .await?
        .into_iter()
        .find(|r| norm(&r.name) == wanted)
        .map(|r| r.name)
        .ok_or_else(|| anyhow::anyhow!("no relic named `{name}`; see `relicview-cli relics`"))
}

fn print_relic(out: &mut impl Write, d: &RelicDetail) -> io::Result<()> {
    let status = if d.vaulted { "vaulted" } else { "farmable" };
    writeln!(out, "{} ({status})", d.relic)?;
    if !d.vaulted {
        let best = |m: &Option<MissionOption>| {
            m.as_ref()
                .map(|m| format!("{}: {:.2}% per reward", describe_mission(m), m.relic_chance))
        };
        writeln!(out, "  ideal:     {}", best(&d.ideal).unwrap_or_default())?;
        let preferred = best(&d.preferred).unwrap_or_else(|| {
            if d.preferred_types.is_empty() {
                "(no preferences set)".into()
            } else {
                "(not in preferred mission types)".into()
            }
        });
        writeln!(out, "  preferred: {preferred}")?;
    }
    writeln!(out, "\n  {}", squad_note(d.chances.players()))?;
    writeln!(
        out,
        "  {:<40} {:<9} {:>8} {:>12} {:>9} {:>8}",
        "ITEM", "RARITY", "INTACT", "EXCEPTIONAL", "FLAWLESS", "RADIANT"
    )?;
    for i in &d.items {
        let c: Vec<String> = i
            .chances
            .iter()
            .map(|c| c.map(|v| format!("{v:.2}%")).unwrap_or_else(|| "-".into()))
            .collect();
        writeln!(
            out,
            "  {:<40} {:<9} {:>8} {:>12} {:>9} {:>8}",
            i.item, i.rarity, c[0], c[1], c[2], c[3]
        )?;
    }
    if !d.sources.is_empty() {
        writeln!(out, "\n  where to farm:")?;
        for m in &d.sources {
            writeln!(out, "  {:>7.2}%  {}", m.relic_chance, describe_mission(m))?;
        }
    }
    Ok(())
}

fn join_or_none<'a>(items: impl IntoIterator<Item = &'a String>) -> String {
    let v: Vec<&str> = items.into_iter().map(String::as_str).collect();
    if v.is_empty() {
        "(none)".into()
    } else {
        v.join(", ")
    }
}

fn describe_mission(m: &MissionOption) -> String {
    let rotation = m
        .rotation
        .as_deref()
        .map(|r| format!(", rotation {r}"))
        .unwrap_or_default();
    format!("{} ({}) {}{rotation}", m.node, m.planet, m.game_mode)
}

fn describe_farm(f: &FarmOption) -> String {
    format!(
        "{} via {}: {:.2}% per reward ({:.2}% relic)",
        describe_mission(&f.mission),
        f.relic,
        f.part_chance,
        f.mission.relic_chance
    )
}

/// The saved chance settings, with the command line's `--players` / `--refinement`
/// applied on top.
async fn chance_settings(
    service: &RelicService,
    players: Option<u8>,
    refinement: Option<Refinement>,
) -> Result<ChanceSettings> {
    let mut chances = service.preferences().await?.chances;
    if let Some(players) = players {
        chances.squad_size = players;
    }
    if let Some(refinement) = refinement {
        chances.refinement = refinement;
    }
    Ok(chances)
}

/// e.g. "chances for 4 players opening the same relic".
fn squad_note(players: u8) -> String {
    if players == 1 {
        "chances for opening one relic solo".to_owned()
    } else {
        format!("chances for {players} players opening the same relic")
    }
}

fn print_plan(out: &mut impl Write, plan: &WarframePlan) -> io::Result<()> {
    writeln!(out, "{}", plan.warframe)?;
    writeln!(
        out,
        "{}, at {}",
        squad_note(plan.chances.players()),
        plan.chances.refinement.name().to_lowercase()
    )?;
    writeln!(
        out,
        "preferred mission types: {}",
        join_or_none(&plan.preferred_types)
    )?;
    for part in &plan.parts {
        writeln!(out, "\n== {}", part.part)?;
        match &part.ideal {
            Some(f) => writeln!(out, "  ideal:     {}", describe_farm(f))?,
            None => writeln!(out, "  ideal:     (all relics vaulted)")?,
        }
        match &part.preferred {
            Some(f) => writeln!(out, "  preferred: {}", describe_farm(f))?,
            None if plan.preferred_types.is_empty() => {
                writeln!(out, "  preferred: (no preferences set)")?
            }
            None => writeln!(
                out,
                "  preferred: (not available in preferred mission types)"
            )?,
        }
        let refinement = plan.chances.refinement.name().to_lowercase();
        for r in &part.relics {
            let where_ = if r.vaulted {
                "vaulted".to_string()
            } else {
                r.ideal.as_ref().map(describe_mission).unwrap_or_default()
            };
            writeln!(
                out,
                "  {:<16} {:<9} {refinement} {:>6.2}%  {where_}",
                r.relic, r.rarity, r.chance
            )?;
        }
    }
    Ok(())
}

fn print_table(out: &mut impl Write, drops: &[DropEntry]) -> io::Result<()> {
    let w_place = drops
        .iter()
        .map(|d| d.place.len())
        .max()
        .unwrap_or(0)
        .max(5);
    let w_item = drops.iter().map(|d| d.item.len()).max().unwrap_or(0).max(4);
    let w_rarity = drops
        .iter()
        .map(|d| d.rarity.as_deref().unwrap_or("-").len())
        .max()
        .unwrap_or(0)
        .max(6);
    writeln!(
        out,
        "{:w_place$}  {:w_item$}  {:w_rarity$}  {:>7}",
        "PLACE", "ITEM", "RARITY", "CHANCE"
    )?;
    for d in drops {
        writeln!(
            out,
            "{:w_place$}  {:w_item$}  {:w_rarity$}  {:>6.2}%",
            d.place,
            d.item,
            d.rarity.as_deref().unwrap_or("-"),
            d.chance
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search() {
        let cli = Cli::try_parse_from([
            "relicview-cli",
            "search",
            "Axi A6",
            "--json",
            "--set",
            "a=1",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Search {
                json: true,
                offline: false,
                ..
            }
        ));
        assert_eq!(cli.config.overrides.len(), 1);
    }

    #[test]
    fn table_aligns_columns() {
        let drops = [DropEntry {
            place: "Axi A6 Relic".into(),
            item: "Zhuge Prime Blueprint".into(),
            rarity: Some("Uncommon".into()),
            chance: 11.0,
        }];
        let mut buf = Vec::new();
        print_table(&mut buf, &drops).unwrap();
        let text = String::from_utf8(buf).unwrap();
        assert!(text.ends_with("Axi A6 Relic  Zhuge Prime Blueprint  Uncommon   11.00%\n"));
    }
}
