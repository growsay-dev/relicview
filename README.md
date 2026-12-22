# RelicView

A desktop companion for planning Prime farming in Warframe. Pick a Prime warframe and
RelicView shows every relic that holds each of its parts, which of those relics you can
still farm, and the best mission to farm each one.

Runs natively on Windows and Linux (x86_64). It includes a command-line tool for
quick lookups and scripting.

## What it does

- **Arsenal → Warframes.** The Arsenal tab groups your gear into sub-tabs; the first,
  **Warframes**, covers Prime warframes. For each part (Blueprint, Neuroptics, Chassis,
  Systems) of a Prime warframe, see:
  - every relic containing it, with the part's rarity and drop chance at your chosen
    refinement
  - which relics are vaulted, meaning no current mission drops them
  - the **ideal** mission: the best place to farm, of any mission type
  - the **preferred** mission: the best place among the mission types you like to run

  A Prime counts as vaulted when at least one part has no farmable relic. Vaulted
  Primes are grayed out in the list, and **Hide vaulted** hides them.
- **Relic pages.** Browse every relic: everything it can drop with the chance at each
  refinement (Intact, Exceptional, Flawless, Radiant), whether it's vaulted, the ideal
  and preferred mission, and every mission that drops it. Relics and warframe parts link
  to each other's pages.
- **Prime Resurgence.** Primes and relics in Varzia's current Prime Resurgence rotation
  are shown in gold, stay visible with **Hide vaulted** on, and the
  status bar says what's in the rotation and until when. Resurgence relics are ordinary
  relics (e.g. Axi B10), so their pages show their full contents. A featured Prime's page
  links the relics Varzia sells for it, and other vaulted Primes show when they were last
  in Resurgence.
- **Prime Legends.** Prime warframes permanently unvaulted by Prime Legends (Update 45:
  Tau), and their relics, are shown in cyan, with a note on their pages. RelicView
  spots them from the drop data: Prime Legends relics are the ones that drop on Perita,
  and a Prime Legends warframe has every part in one of them.
- **Sorting.** The warframe and relic lists have a **Sort** dropdown: **Name**
  (alphabetical, with "Lith A2" before "Lith A10") or **Source** (Prime Legends, then
  Prime Resurgence, then standard, then vaulted, each alphabetical). Each list remembers
  its choice.
- **Squad drop chances.** Every page with relic chances (Arsenal, Relics, Search) has a
  **Players** dropdown, 1 to 4 (4 by default). Chances are shown for a squad where
  everyone opens the same relic at the same refinement: each player can pick any reward
  revealed in the squad, so the chance is 1 − (1 − p)^players. A 2% Rare becomes about
  7.8% with 4 players. The choice is remembered and shared by all pages.
- **Refinement.** Next to Players, a **Refinement** dropdown (Intact, Exceptional,
  Flawless, Radiant; Intact by default) picks the refinement you open relics at. Warframe
  pages show each relic's chance at that refinement and choose the ideal and preferred
  missions with it, since refining makes Commons less likely and Uncommons and Rares more
  likely. Relic pages list all four refinements and highlight the chosen one.
- **Mission preferences.** Check the mission types you enjoy (Survival, Capture, Defense…)
  and RelicView remembers them.
- **Search.** Look up any relic, item or mission across all drop tables.
- **Rotation help.** Hover over a mission's rotation (A, B, C or end of mission) to see
  what earns that reward in its mission type, e.g. "Survival, rotation C: at 20 minutes
  (then 40, and so on)". The **Wiki** tab lists these rules for every mission type that
  drops relics, with links to the [Warframe wiki](https://wiki.warframe.com/w/Mission_Rewards)
  pages they come from. Where the wiki doesn't say what decides a rotation (some
  Assassination, Skirmish and Circuit tables), RelicView says so rather than guessing.
- **Theme.** Switch between dark and light mode in Settings, and pick your own Prime
  Resurgence and Prime Legends highlight colors as hex codes (e.g. `#F2C254`), or leave
  them on **Automatic** for a gold and a cyan that suit the theme.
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

Download the latest release from the
[Releases page](https://github.com/growsay-dev/relicview/releases/latest):

- **Windows:** run `RelicView-<version>-setup.exe`. It installs for your user only (no admin
  rights needed), adds a Start menu shortcut, and can add `relicview-cli` to your PATH.
  Prefer no installer? Unzip `RelicView-<version>-windows-x86_64.zip` and run
  `relicview.exe`.
- **Linux** (x86_64, glibc 2.35 or newer: Ubuntu 22.04, Debian 12, Fedora 36 and later):
  extract `RelicView-<version>-linux-x86_64.tar.gz` and run `./install.sh`, which installs
  to `~/.local` without root (`./install.sh --uninstall` removes it). Or just run
  `./relicview` from the extracted folder.

The release notes explain the Windows SmartScreen warning and how to check your download
against `SHA256SUMS`.

Start RelicView from your app menu, or from a terminal to open it straight on a warframe:
`relicview --warframe volt`.

On first launch RelicView downloads the drop tables (a few seconds). Then:

1. Open **Settings** and check the mission types you like to run.
2. Open **Arsenal** and pick a Prime, or **Relics** and pick a relic.

The sidebar collapses to icons with the ☰ button at its top; the icons still switch
pages, and the choice is remembered.

### Command line

`relicview-cli` gives the same information in a terminal. Results go to stdout and
messages to stderr, so it can be piped (`--json` for machine-readable output).

```
relicview-cli warframe volt              # parts, relics, ideal and preferred missions
relicview-cli warframe volt --refinement radiant --players 1   # override saved choices
relicview-cli warframe volt --json
relicview-cli warframes --farmable       # list Prime warframes (omit --farmable to include vaulted)
relicview-cli relic "Axi A6"             # relic contents and where to farm it
relicview-cli relics --farmable          # list relics (omit --farmable to include vaulted)
relicview-cli resurgence                 # current Prime Resurgence rotation (--json too)
relicview-cli relic "Axi A6" --players 1 # chances for one relic opened solo (1-4)
relicview-cli prefs set survival capture # preferred mission types (prefs show / clear)
relicview-cli prefs players 4            # default squad size for relic chances
relicview-cli prefs refinement radiant   # default refinement for warframe plans
relicview-cli search "Axi A6"            # search all drop tables
relicview-cli refresh                    # check for new drop tables
relicview-cli paths                      # where settings and data are stored
```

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
window managers and window-position scripts can recognize it. The app doesn't save its own
window position, so it won't conflict with tools that do. `--x`/`--y` work on Windows and
X11; on Wayland the compositor decides where windows go.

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
