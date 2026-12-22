# RelicView

A desktop companion for planning Prime farming in Warframe. Pick a Prime warframe and
RelicView shows every relic that holds each of its parts, which of those relics you can
still farm, and the best mission to farm each one.

Runs natively on Windows and Linux (x86_64). It includes a command-line tool for
quick lookups and scripting.

## What it does

- **Warframe pages.** For each part (Blueprint, Neuroptics, Chassis, Systems) of a Prime
  warframe, see:
  - every relic containing it, with the part's rarity and drop chance at Intact and Radiant
  - which relics are vaulted, meaning no current mission drops them
  - the **ideal** mission: the best place to farm, of any mission type
  - the **preferred** mission: the best place among the mission types you like to run

  A Prime counts as vaulted when at least one part has no farmable relic. Vaulted
  Primes are greyed out in the list, and **Hide vaulted** hides them.
- **Relic pages.** Browse every relic: everything it can drop with the chance at each
  refinement (Intact, Exceptional, Flawless, Radiant), whether it's vaulted, the ideal
  and preferred mission, and every mission that drops it. Relics and warframe parts link
  to each other's pages.
- **Prime Resurgence.** Primes and relics in Varzia's current Prime Resurgence rotation
  are shown in gold and listed first, stay visible with **Hide vaulted** on, and the
  status bar says what's in the rotation and until when. Resurgence relics are ordinary
  relics (e.g. Axi B10), so their pages show their full contents. A featured Prime's page
  links the relics Varzia sells for it, and other vaulted Primes show when they were last
  in Resurgence.
- **Mission preferences.** Tick the mission types you enjoy (Survival, Capture, Defense…)
  and RelicView remembers them.
- **Search.** Look up any relic, item or mission across all drop tables.
- **Rotation help.** Hover over a mission's rotation (A, B, C or end of mission) to see
  what earns that reward in its mission type, e.g. "Survival, rotation C: at 20 minutes
  (then 40, and so on)". The **Wiki** tab lists these rules for every mission type that
  drops relics, with links to the [Warframe wiki](https://wiki.warframe.com/w/Mission_Rewards)
  pages they come from. Where the wiki doesn't say what decides a rotation (some
  Assassination, Skirmish and Circuit tables), RelicView says so rather than guessing.
- **Theme.** Switch between dark and light mode in Settings, and pick your own Prime
  Resurgence highlight colour as a hex code (e.g. `#F2C254`), or leave it on
  **Automatic** for a gold that suits the theme.
- **Works offline.** Drop tables are kept locally and refreshed automatically when
  Digital Extremes publishes new ones. The last Prime Resurgence rotation is cached too,
  and checked again when it ends.

### How "best" is decided

Missions are ranked by the chance that a single mission reward gets you the part: the
chance the reward is the relic, times the chance of the part when the relic is opened
Intact. Ties go to the faster reward: end of mission first, then rotation A, B, C.
Hover over a result in the app to see the breakdown and what the rotation takes.

Not yet included: how long each rotation takes, bounty rewards (Cetus, Cambion Drift),
and event-only nodes.

## Safe to use alongside the game

RelicView **does not interact with Warframe in any way**:

- It never reads, writes or scans game files, logs, memory or network traffic.
- It doesn't need the game installed, and it doesn't use a Warframe account or login.
- It only downloads Digital Extremes' public drop tables and the public Prime Resurgence
  stock, through the community-run [warframestat.us](https://warframestat.us) API
  (`drops.warframestat.us` and `api.warframestat.us`). It makes no other network
  connections, only over HTTPS, and limits how much data it will accept from them.

## Getting started

There are no prebuilt releases yet; build it from source (see [Building](#building)).

```
cargo gui                       # open the app
cargo gui -- --warframe volt    # open straight on a warframe
```

On first launch RelicView downloads the drop tables (a few seconds). Then:

1. Open **Settings** and tick the mission types you like to run.
2. Open **Warframes** and pick a Prime, or **Relics** and pick a relic.

The sidebar collapses to icons with the ☰ button at its top; the icons still switch
pages, and the choice is remembered.

### Command line

`relicview-cli` gives the same information in a terminal. Results go to stdout and
messages to stderr, so it can be piped (`--json` for machine-readable output).

```
relicview-cli warframe volt              # parts, relics, ideal and preferred missions
relicview-cli warframe volt --json
relicview-cli warframes --farmable       # list Prime warframes (omit --farmable to include vaulted)
relicview-cli relic "Axi A6"             # relic contents and where to farm it
relicview-cli relics --farmable          # list relics (omit --farmable to include vaulted)
relicview-cli resurgence                 # current Prime Resurgence rotation (--json too)
relicview-cli prefs set survival capture # preferred mission types (prefs show / clear)
relicview-cli search "Axi A6"            # search all drop tables
relicview-cli refresh                    # check for new drop tables
relicview-cli paths                      # where settings and data are stored
```

During development, `cargo cli -- <command>` runs the same tool.

## Configuration

Settings are layered; later layers override earlier ones:

1. Built-in defaults: [`crates/relicview-core/config/default.toml`](crates/relicview-core/config/default.toml)
2. An optional user file containing only the keys you want to change:
   - Linux: `~/.config/relicview/config.toml`
   - Windows: `%APPDATA%\relicview\config\config.toml`
3. Environment variables: `RELICVIEW_<SECTION>__<KEY>`, e.g. `RELICVIEW_API__TIMEOUT_SECS=30`
4. Command-line flags: `--config FILE`, `--set section.key=value`, and for the app
   `--width`, `--height`, `--x`, `--y`, `--maximized`, `--warframe NAME`, `--relic NAME`

Your preferences (mission types, sidebar state, Hide vaulted, theme), the downloaded drop tables and the
cached Prime Resurgence rotation are stored in a local SQLite database:

- Linux: `~/.local/share/relicview/relicview.db`
- Windows: `%APPDATA%\relicview\data\relicview.db`

### Window placement

The app window always has the app ID / window class `relicview` and the title `RelicView`, so
window managers and window-position scripts can recognise it. The app doesn't save its own
window position, so it won't conflict with tools that do. `--x`/`--y` work on Windows and
X11; on Wayland the compositor decides where windows go.

## Building

Requires the Rust toolchain ([rustup](https://rustup.rs)). Run commands from the
repository root.

```
cargo gui                                   # build and run the app (debug)
cargo cli -- warframe volt                  # build and run the CLI (debug)
cargo build --release                       # target/release/relicview and relicview-cli
cargo test --workspace --all-features       # tests (offline)
cargo test --workspace -- --ignored         # tests that use the live API
cargo clippy --workspace --all-targets --all-features
```

### Project layout

A Cargo workspace with one shared library and two small programs:

```
crates/relicview-core/   library: config, API clients, SQLite storage, farming logic
crates/relicview-gui/    the desktop app (egui), binary `relicview`
crates/relicview-cli/    the command-line tool, binary `relicview-cli` (no GUI dependencies)
packaging/               Windows installer script, Linux .desktop file and installer
scripts/                 packaging scripts
assets/                  icon (SVG source plus generated PNG and ICO)
```

New features usually go in `relicview-core` first; the app and the CLI then call them.

### Packaging

| Script | Output in `dist/` |
|---|---|
| `scripts/package-linux.sh` | `RelicView-<version>-linux-x86_64.tar.gz`, containing an `install.sh` that installs to `~/.local` (no root; `--uninstall` removes it) |
| `scripts/package-windows.sh` | `RelicView-<version>-setup.exe` (installer) and `RelicView-<version>-windows-x86_64.zip` (portable) |

The Windows packages are cross-compiled from Linux. They need
`rustup target add x86_64-pc-windows-gnu`, the MinGW-w64 GCC toolchain and NSIS (`makensis`).
The installer installs for the current user without an admin prompt. It adds a Start menu
shortcut, an optional desktop shortcut, and can add `relicview-cli` to PATH. Uninstalling
keeps your preferences and data. `/S` installs silently.

Windows builds can be tested on Linux with Wine:
`wine target/x86_64-pc-windows-gnu/release/relicview-cli.exe warframe volt`.

### Releasing

Releases are built by GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)),
free for public repositories:

1. Set the version in `Cargo.toml` (`[workspace.package]`) and commit.
2. `git tag v<version> && git push origin v<version>`
3. The workflow runs the tests, builds the Linux tarball (in an Ubuntu 22.04 container, so
   it runs on glibc 2.35 and newer) and the Windows installer and zip, writes
   `SHA256SUMS`, and creates a **draft** release with the notes from
   [`packaging/release-notes.md`](packaging/release-notes.md).
4. Review the draft on GitHub, fill in "What's new", and publish it.

Running the workflow by hand (Actions → Release → Run workflow) builds the files without
creating a release; they appear under the run's Artifacts.

### Debug screenshots

Debug builds can capture their own window, and only that window, for checking layout:

```
RELICVIEW_SCREENSHOT=/tmp/shot.ppm cargo gui -- --warframe volt
```

The app captures the window once loading finishes, then quits.
`RELICVIEW_SCREENSHOT_PAGE=relics` (or `search`, `wiki`, `settings`) captures a different
page instead. `RELICVIEW_SCREENSHOT_SCROLL=x,y,lines` puts the pointer at (x, y) and
scrolls the mouse wheel there first, for checking scrolled layouts (negative `lines`
scrolls up). With `lines` set to 0 it just hovers, long enough for tooltips to appear.

### Changing the icon

`assets/icon.svg` is the source. After editing it, regenerate the PNG and ICO (needs
`rsvg-convert` and Python with Pillow):

```
for s in 16 24 32 48 64 128 256; do rsvg-convert -w $s -h $s assets/icon.svg -o /tmp/icon-$s.png; done
cp /tmp/icon-256.png assets/icon-256.png
python3 -c 'from PIL import Image; s=[16,24,32,48,64,128,256]; i=[Image.open(f"/tmp/icon-{n}.png") for n in s]; i[-1].save("assets/icon.ico", sizes=[(n,n) for n in s], append_images=i[:-1])'
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for
inclusion in this project by you, as defined in the Apache-2.0 license, shall be dual
licensed as above, without any additional terms or conditions.

The drop data RelicView downloads belongs to Digital Extremes and is not covered by
this license.

## Disclaimer

RelicView is an unofficial, fan-made tool. It is not affiliated with, endorsed by,
sponsored by or approved by Digital Extremes Ltd. Warframe and the Warframe logo are
registered trademarks of Digital Extremes Ltd. All game content and data belong to
their respective owners.
