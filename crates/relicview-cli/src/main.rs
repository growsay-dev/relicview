//! `relicview-cli`: query RelicView's data from a terminal or script.
//! Results go to stdout; logs and warnings go to stderr, so piping stays clean.

use std::io::{self, Write};

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use relicview_core::args::ConfigArgs;
use relicview_core::numbers::with_thousands_separators;
use relicview_core::{
    AppDirs, ArsenalKind, ArsenalPlan, ChanceSettings, DarkSectorMission, DropEntry, DropSource,
    EnemyLevels, FarmOption, MissionOption, NonPrimeSummary, PartDrop, PartPlan, PartRecipe,
    PlanetMission, PrimeSummary, Refinement, RefreshOutcome, RelicDetail, RelicService,
    ResourceDetail, ResourceMission, ResourceSpot, Source, logging,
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
    /// List warframes: the Primes in the relic tables (vaulted ones marked), then the
    /// rest.
    Warframes {
        /// Only warframes whose parts can all currently be farmed.
        #[arg(long)]
        farmable: bool,
    },
    /// Show where to get a warframe's parts (relics for a Prime) and what building them
    /// takes, e.g. `warframe "volt prime"` or `warframe ash`.
    Warframe(PrimeArgs),
    /// List weapons by kind: the Primes in the relic tables (vaulted ones marked), then
    /// the rest.
    Weapons {
        /// Only this kind of weapon.
        #[arg(long, value_enum)]
        kind: Option<WeaponKind>,
        /// Only weapons whose parts can all currently be farmed.
        #[arg(long)]
        farmable: bool,
    },
    /// Show where to get a weapon's parts (relics for a Prime) and what building them
    /// takes, e.g. `weapon "braton prime"` or `weapon lex`.
    Weapon(PrimeArgs),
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
    /// List every resource RelicView knows about.
    Resources,
    /// Show where a resource drops and what needs it, e.g. `resource neurodes`.
    Resource {
        name: String,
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

/// Arguments of `warframe` and `weapon`.
#[derive(Debug, Args)]
struct PrimeArgs {
    /// Name, e.g. "Volt" or "Volt Prime" (case-insensitive).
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
}

/// The `--kind` of `weapons`.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum WeaponKind {
    Primary,
    Secondary,
    Melee,
}

impl WeaponKind {
    fn prime_kind(self) -> ArsenalKind {
        match self {
            WeaponKind::Primary => ArsenalKind::Primary,
            WeaponKind::Secondary => ArsenalKind::Secondary,
            WeaponKind::Melee => ArsenalKind::Melee,
        }
    }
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
    /// Set the refinement that Arsenal plans (warframes and weapons) use, e.g. `prefs refinement radiant`.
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
            // The non-Primes come with the recipes.
            refresh_recipes(&service).await;
            let non_primes = service.non_prime_summaries().await?;
            let mut out = io::stdout().lock();
            let primes = service.prime_summaries().await?;
            print_primes(&mut out, &primes, ArsenalKind::Warframe, farmable)?;
            print_non_primes(&mut out, &non_primes, ArsenalKind::Warframe, farmable)?;
        }
        Command::Weapons { kind, farmable } => {
            let service = open_with_data(&cfg, &dirs).await?;
            // Which Primes are weapons comes with the recipes.
            refresh_recipes(&service).await;
            let summaries = service.prime_summaries().await?;
            let non_primes = service.non_prime_summaries().await?;
            let kinds = match kind {
                Some(kind) => vec![kind.prime_kind()],
                None => vec![
                    ArsenalKind::Primary,
                    ArsenalKind::Secondary,
                    ArsenalKind::Melee,
                ],
            };
            let mut out = io::stdout().lock();
            for (n, kind) in kinds.iter().enumerate() {
                if kinds.len() > 1 {
                    let blank_line = if n == 0 { "" } else { "\n" };
                    writeln!(out, "{blank_line}== {}", kind_heading(*kind))?;
                }
                print_primes(&mut out, &summaries, *kind, farmable)?;
                print_non_primes(&mut out, &non_primes, *kind, farmable)?;
            }
        }
        Command::Warframe(args) => {
            let service = open_with_data(&cfg, &dirs).await?;
            let is_warframe = |kind: ArsenalKind| kind == ArsenalKind::Warframe;
            refresh_recipes(&service).await;
            let warframe = resolve_item(&service, &args.name, is_warframe, "warframes").await?;
            show_plan(&service, &warframe, &args).await?;
        }
        Command::Weapon(args) => {
            let service = open_with_data(&cfg, &dirs).await?;
            refresh_recipes(&service).await;
            let is_weapon = |kind: ArsenalKind| kind != ArsenalKind::Warframe;
            let weapon = resolve_item(&service, &args.name, is_weapon, "weapons").await?;
            show_plan(&service, &weapon, &args).await?;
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
        Command::Resources => {
            let service = open_with_data(&cfg, &dirs).await?;
            refresh_recipes(&service).await;
            let mut out = io::stdout().lock();
            for r in service.resources().await? {
                let tag = match r.used_in {
                    0 => String::new(),
                    1 => "  (used in 1 Prime part)".to_owned(),
                    n => format!("  (used in {n} Prime parts)"),
                };
                writeln!(out, "{}{tag}", r.name)?;
            }
        }
        Command::Resource { name, json } => {
            let service = open_with_data(&cfg, &dirs).await?;
            refresh_recipes(&service).await;
            let resource = resolve_resource(&service, &name).await?;
            let detail = service.resource_detail(&resource).await?;
            let mut out = io::stdout().lock();
            if json {
                serde_json::to_writer_pretty(&mut out, &detail)?;
                writeln!(out)?;
            } else {
                print_resource(&mut out, &detail)?;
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
                    writeln!(out, "weapons:   {}", join_or_none(&r.weapons))?;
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
    } else if !service.import_is_current().await? {
        // This version of RelicView stores more from the drop data than the one that
        // imported it. Without a connection, carry on with what's there.
        eprintln!("updating the drop data for this version of RelicView...");
        if let Err(e) = service.refresh_drop_data(false).await {
            eprintln!("warning: couldn't update the drop data: {e:#}");
        }
    }
    Ok(service)
}

/// One line of `warframes` or `weapons`: the name, and whether it's vaulted or in Prime
/// Legends.
fn print_summary(out: &mut impl Write, w: &PrimeSummary) -> io::Result<()> {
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
    writeln!(out, "{}{tag}", w.name)
}

/// The Primes of `kind` under a heading, leaving out vaulted ones if `farmable`.
fn print_primes(
    out: &mut impl Write,
    primes: &[PrimeSummary],
    kind: ArsenalKind,
    farmable: bool,
) -> io::Result<()> {
    let mut shown = primes
        .iter()
        .filter(|w| w.kind == kind && !(w.vaulted() && farmable))
        .peekable();
    if shown.peek().is_some() {
        writeln!(out, "-- Prime")?;
    }
    for w in shown {
        print_summary(out, w)?;
    }
    Ok(())
}

/// The non-Primes of `kind`: those whose parts are in the drop tables, then the rest
/// (unless `farmable`), each under a heading.
fn print_non_primes(
    out: &mut impl Write,
    non_primes: &[NonPrimeSummary],
    kind: ArsenalKind,
    farmable: bool,
) -> io::Result<()> {
    let of_kind = || non_primes.iter().filter(move |n| n.kind == kind);
    let groups = [
        ("-- Non-Prime", true),
        (
            "-- No drop data yet (the Market, quests, the Clan Dojo, vendors, ...)",
            false,
        ),
    ];
    for (heading, has_drops) in groups {
        if farmable && !has_drops {
            continue;
        }
        let mut group = of_kind().filter(|n| n.has_drops == has_drops).peekable();
        if group.peek().is_some() {
            writeln!(out, "{heading}")?;
        }
        for n in group {
            writeln!(out, "{}", n.name)?;
        }
    }
    Ok(())
}

fn kind_heading(kind: ArsenalKind) -> &'static str {
    match kind {
        ArsenalKind::Warframe => "Warframes",
        ArsenalKind::Primary => "Primary",
        ArsenalKind::Secondary => "Secondary",
        ArsenalKind::Melee => "Melee",
    }
}

/// Find a warframe or weapon by name, ignoring case, among the kinds `wanted_kind`
/// accepts. A name nothing is called exactly can leave out " Prime" ("kullervo" ->
/// "Kullervo Prime" before there was a non-Prime Kullervo in the lists; "volt" is Volt
/// and "volt prime" Volt Prime). `list_command` is the command that lists them, for the
/// error message.
async fn resolve_item(
    service: &RelicService,
    name: &str,
    wanted_kind: impl Fn(ArsenalKind) -> bool,
    list_command: &str,
) -> Result<String> {
    let wanted = name.trim().to_lowercase();
    let primes = service.primes().await?;
    let non_primes = service.non_prime_summaries().await?;
    let candidates: Vec<&String> = primes
        .iter()
        .map(|(prime, kind)| (prime, *kind))
        .chain(non_primes.iter().map(|n| (&n.name, n.kind)))
        .filter(|(_, kind)| wanted_kind(*kind))
        .map(|(name, _)| name)
        .collect();
    let exact = candidates.iter().find(|c| c.to_lowercase() == wanted);
    let without_prime = || {
        let with_prime = format!("{wanted} prime");
        candidates.iter().find(|c| c.to_lowercase() == with_prime)
    };
    exact
        .or_else(without_prime)
        .map(|found| found.to_string())
        .ok_or_else(|| {
            anyhow::anyhow!("nothing named `{name}`; see `relicview-cli {list_command}`")
        })
}

/// Print (or write as JSON) the farming plan of `prime`, for `warframe` and `weapon`.
async fn show_plan(service: &RelicService, prime: &str, args: &PrimeArgs) -> Result<()> {
    let chances = chance_settings(service, args.players, args.refinement).await?;
    refresh_recipes(service).await;
    let plan = service.arsenal_plan(prime, Some(chances)).await?;
    let mut out = io::stdout().lock();
    if args.json {
        serde_json::to_writer_pretty(&mut out, &plan)?;
        writeln!(out)?;
    } else {
        print_plan(&mut out, &plan)?;
    }
    Ok(())
}

/// Get the crafting recipes if they're missing or a week old. Everything still works
/// without them, so a failure is only a warning.
async fn refresh_recipes(service: &RelicService) {
    if let Err(e) = service.refresh_recipes().await {
        eprintln!("warning: couldn't download crafting recipes: {e:#}");
    }
}

/// Find a resource by name, ignoring case ("neurodes" -> "Neurodes").
async fn resolve_resource(service: &RelicService, name: &str) -> Result<String> {
    let wanted = name.trim().to_lowercase();
    service
        .resources()
        .await?
        .into_iter()
        .map(|r| r.name)
        .find(|n| n.to_lowercase() == wanted)
        .ok_or_else(|| {
            anyhow::anyhow!("no resource named `{name}` (see `relicview-cli resources`)")
        })
}

fn print_resource(out: &mut impl Write, d: &ResourceDetail) -> io::Result<()> {
    writeln!(out, "{}", d.name)?;
    if let Some(description) = &d.description {
        writeln!(out, "{description}")?;
    }
    if let Some(rarity) = &d.planet_rarity {
        writeln!(out, "\n{rarity} planet resource: {}", d.planets.join(", "))?;
    }
    if let Some(spot) = &d.suggested {
        writeln!(out, "\nsuggested: {}", describe_resource_spot(spot))?;
    }
    if let Some(spot) = &d.preferred {
        writeln!(out, "preferred: {}", describe_resource_spot(spot))?;
    }
    if !d.dark_sectors.is_empty() {
        writeln!(out, "\ndark sectors on those planets (suggested first):")?;
        for dark_sector in &d.dark_sectors {
            writeln!(out, "  {}", describe_dark_sector(dark_sector))?;
        }
    }
    if !d.used_in.is_empty() {
        writeln!(out, "\nused in:")?;
        for u in &d.used_in {
            writeln!(
                out,
                "  {} {} {}",
                with_thousands_separators(u.count),
                u.prime,
                u.part
            )?;
        }
    }
    writeln!(
        out,
        "\nmission rewards, highest chance first ({}):",
        d.missions.len()
    )?;
    for drop in &d.missions {
        let stacks: Vec<String> = drop
            .stacks
            .iter()
            .map(|s| format!("{}× {:.2}%", s.amount, s.chance))
            .collect();
        writeln!(
            out,
            "  {:>6.2}%  {}  [{}; {:.2} per reward]",
            drop.mission.chance,
            describe_resource_place(&drop.mission),
            stacks.join(", "),
            drop.expected_amount
        )?;
    }
    writeln!(out, "\nenemies ({}):", d.enemies.len())?;
    for e in &d.enemies {
        writeln!(out, "  {:>6.2}%  {}", e.chance, e.enemy)?;
    }
    Ok(())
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

fn print_plan(out: &mut impl Write, plan: &ArsenalPlan) -> io::Result<()> {
    writeln!(out, "{}", plan.name)?;
    if plan.from_relics {
        writeln!(
            out,
            "{}, at {}",
            squad_note(plan.chances.players()),
            plan.chances.refinement.name().to_lowercase()
        )?;
    }
    if let Some(price) = plan.market_price {
        writeln!(out, "sold at the Market for {}", price.describe())?;
    }
    writeln!(
        out,
        "preferred mission types: {}",
        join_or_none(&plan.preferred_types)
    )?;
    // A weapon's only recipe is its blueprint's, so the total would just repeat it.
    let parts_with_recipes = plan.parts.iter().filter(|p| p.recipe.is_some()).count();
    if let Some(total) = &plan.total_recipe
        && parts_with_recipes > 1
    {
        writeln!(out, "\n== All parts")?;
        print_recipe(out, total)?;
    }
    if plan.parts.is_empty() {
        writeln!(out, "\n{}", no_recipe_note(plan))?;
    }
    for part in &plan.parts {
        if part.needed > 1 {
            writeln!(out, "\n== {} (needs {})", part.part, part.needed)?;
        } else {
            writeln!(out, "\n== {}", part.part)?;
        }
        if !plan.from_relics {
            print_part_drops(out, plan, part)?;
            if let Some(recipe) = &part.recipe {
                print_recipe(out, recipe)?;
            }
            continue;
        }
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
        if let Some(recipe) = &part.recipe {
            print_recipe(out, recipe)?;
        }
    }
    Ok(())
}

/// Shown for an item DE's export has no recipe for.
fn no_recipe_note(plan: &ArsenalPlan) -> String {
    format!(
        "DE's game data has no recipe for {}, so it has no parts to farm: it's bought or \
         earned whole (from the Market, a quest or a vendor, for example).",
        plan.name
    )
}

/// Where a non-Prime's part drops: the best place, the best among the preferred mission
/// types, and every place.
fn print_part_drops(out: &mut impl Write, plan: &ArsenalPlan, part: &PartPlan) -> io::Result<()> {
    if part.drops.is_empty() {
        return writeln!(out, "  (not in the drop tables)");
    }
    if let Some(d) = &part.best_drop {
        writeln!(out, "  best:      {}", describe_drop(d))?;
    }
    match &part.preferred_drop {
        Some(d) => writeln!(out, "  preferred: {}", describe_drop(d))?,
        None if plan.preferred_types.is_empty() => {
            writeln!(out, "  preferred: (no preferences set)")?
        }
        None => writeln!(out, "  preferred: (no mission of a preferred type)")?,
    }
    for d in &part.drops {
        writeln!(out, "  {:>6.2}%  {}", d.chance, describe_source(&d.source))?;
    }
    Ok(())
}

/// e.g. "Tolstoj (Mercury) Assassination: 22.56% per reward".
fn describe_drop(d: &PartDrop) -> String {
    let per = match d.source {
        DropSource::Enemy { .. } => "per kill",
        _ => "per reward",
    };
    format!("{}: {:.2}% {per}", describe_source(&d.source), d.chance)
}

/// e.g. "Tolstoj (Mercury) Assassination" or "Level 30 - 40 Orb Vallis Bounty, rotation
/// A, Stage 3".
fn describe_source(source: &DropSource) -> String {
    let rotation = |r: &Option<String>| {
        r.as_deref()
            .map(|r| format!(", rotation {r}"))
            .unwrap_or_default()
    };
    match source {
        DropSource::Mission {
            planet,
            node,
            game_mode,
            rotation: r,
        } => format!("{node} ({planet}) {game_mode}{}", rotation(r)),
        DropSource::Bounty {
            bounty,
            rotation: r,
            stage,
        } => {
            let stage = stage
                .as_deref()
                .map(|s| format!(", {s}"))
                .unwrap_or_default();
            format!("{bounty}{}{stage}", rotation(r))
        }
        DropSource::Enemy { enemy } => format!("{enemy} (enemy)"),
        DropSource::Key { key, rotation: r } => format!("{key} (key){}", rotation(r)),
        DropSource::Special {
            mission,
            rotation: r,
        } => format!("{mission}{}", rotation(r)),
        DropSource::Sortie => "Sortie".to_owned(),
    }
}

fn print_recipe(out: &mut impl Write, recipe: &PartRecipe) -> io::Result<()> {
    writeln!(
        out,
        "  crafting: {} credits",
        with_thousands_separators(recipe.credits)
    )?;
    for need in &recipe.resources {
        writeln!(
            out,
            "    {} {}",
            with_thousands_separators(need.count),
            need.name
        )?;
        if !need.planets.is_empty() {
            writeln!(out, "      planets:   {}", need.planets.join(", "))?;
        }
        if let Some(spot) = &need.suggested {
            writeln!(out, "      suggested: {}", describe_resource_spot(spot))?;
        }
        if let Some(spot) = &need.preferred {
            writeln!(out, "      preferred: {}", describe_resource_spot(spot))?;
        }
        if let Some(e) = &need.enemy {
            writeln!(
                out,
                "      enemy:     {} ({:.2}% per kill)",
                e.enemy, e.chance
            )?;
        }
    }
    for item in &recipe.other_items {
        let built_from = if item.from_relics {
            "its own relics"
        } else {
            "its own blueprint"
        };
        writeln!(
            out,
            "    {} {} (built from {built_from}, see `relicview-cli weapon`)",
            item.count, item.name
        )?;
    }
    Ok(())
}

/// "Zabala (Eris Mortem) Dark Sector Survival: +30% resource drop chance", or a mission
/// reward as in [`describe_resource_mission`].
fn describe_resource_spot(spot: &ResourceSpot) -> String {
    match spot {
        ResourceSpot::DarkSector(d) => describe_dark_sector(d),
        ResourceSpot::Planet(m) => describe_planet_mission(m),
        ResourceSpot::Reward(m) => describe_resource_mission(m),
    }
}

/// "Ani (Void) Survival: enemy level 20-25".
fn describe_planet_mission(m: &PlanetMission) -> String {
    format!(
        "{} ({}) {}: {}",
        m.node,
        m.planet,
        m.game_mode,
        describe_levels(m.levels)
    )
}

/// "enemy level 20-25".
fn describe_levels(levels: Option<EnemyLevels>) -> String {
    match levels {
        Some(l) => format!("enemy level {}-{}", l.min, l.max),
        None => "enemy level unknown".to_owned(),
    }
}

/// "Zabala (Eris Mortem) Dark Sector Survival: +30% resource drop chance, enemy level
/// 35-45".
fn describe_dark_sector(d: &DarkSectorMission) -> String {
    format!(
        "{} ({}) Dark Sector {}: +{}% resource drop chance, {}",
        d.node,
        d.planet,
        d.game_mode,
        d.resource_bonus,
        describe_levels(d.levels)
    )
}

/// "Marduk (Caches) (Void) Caches, rotation B: 15.18% per reward".
fn describe_resource_mission(m: &ResourceMission) -> String {
    format!(
        "{}: {:.2}% per reward",
        describe_resource_place(m),
        m.chance
    )
}

/// "Marduk (Caches) (Void) Caches, rotation B".
fn describe_resource_place(m: &ResourceMission) -> String {
    let rotation = m
        .rotation
        .as_deref()
        .map(|r| format!(", rotation {r}"))
        .unwrap_or_default();
    format!("{} ({}) {}{rotation}", m.node, m.planet, m.game_mode)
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
