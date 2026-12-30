# RelicView

A desktop companion for planning Prime farming in Warframe. Pick a Prime warframe or
weapon and RelicView shows every relic that holds each of its parts, which of those relics
you can still farm, and the best mission to farm each one.

Runs natively on Windows and Linux (x86_64). It includes a command-line tool for
quick lookups and scripting.

## What it does

- **Arsenal.** The Arsenal tab has a sub-tab for each kind of warframe and weapon:
  **Warframes**, **Primary**, **Secondary** and **Melee**. Each lists the Primes first,
  then every non-Prime (see **Non-Primes** below). For each part of a Prime (Blueprint,
  Neuroptics, Chassis and Systems for a warframe; Barrel, Receiver, Stock, Blade, Handle
  and the like for a weapon), see:
  - every relic containing it, with the part's rarity and drop chance at your chosen
    refinement
  - which relics are vaulted, meaning no current mission drops them
  - the **ideal** mission: the best place to farm, of any mission type
  - the **preferred** mission: the best place among the mission types you like to run

  A Prime counts as vaulted when at least one part has no farmable relic. Vaulted
  Primes are grayed out in the list, and **Hide vaulted** hides them. A part a weapon
  takes more than one of is marked, e.g. **Blade ×2** on Nami Skyla Prime. Which Primes
  are primary, secondary or melee weapons comes from Digital Extremes' game data,
  downloaded with the crafting recipes, so the weapon tabs fill in once those are
  downloaded. Prime sentinels and their weapons, arch-guns, archwings and Kubrow collars
  aren't covered.
- **Non-Primes.** Below the Primes, each Arsenal tab lists every other warframe and
  weapon in Digital Extremes' game data, in two groups:
  - **Non-Prime**: at least one part is in the drop tables. Each part shows its
    **ideal** source (the most likely place to get it), the **preferred** one (the most
    likely mission of your preferred mission types), and **Where it drops**: every
    mission reward, bounty stage (Cetus, Orb Vallis, Cambion Drift, the Zariman, the
    Sanctum Anatomica, Höllvania), enemy, key mission, special mission (Arbitrations, the
    Kuva Flood, ...) and Sortie reward that can give it, most likely first.
  - **No drop data yet**: none of its parts are in the drop tables. These come from
    places the tables don't cover, such as the Market, quests, the Clan Dojo, syndicates
    and other vendors.

  A non-Prime sold at the Market shows its price at the top of its page, in platinum
  and, if its blueprint is sold too, credits. Some items sold only for credits (Lex,
  Braton) have no price listed in the data yet.

  The **Show** dropdown above the list picks **All** (the default), only **Primes** or
  only **Non-Primes**; the headings of the groups it hides go too. **Hide vaulted** and
  **Sort** only apply to Primes, so they're grayed out while only non-Primes show.

  Each Arsenal tab remembers what was last open on it, also after a restart, and opens
  on it again (the first item of its list if nothing has been opened there yet).

  Every non-Prime page also shows what each part takes to build, like a Prime's. A few
  items have no recipe in the game data (Lex, for one); their page says so.
- **Relic pages.** Browse every relic: everything it can drop with the chance at each
  refinement (Intact, Exceptional, Flawless, Radiant), whether it's vaulted, the ideal
  and preferred mission, and every mission that drops it. Relics and Prime parts link
  to each other's pages.
- **Prime Resurgence.** Primes and relics in Varzia's current Prime Resurgence rotation
  are shown in gold, stay visible with **Hide vaulted** on, and the
  status bar says what's in the rotation and until when. Resurgence relics are ordinary
  relics (e.g. Axi B10), so their pages show their full contents. A featured Prime's page
  links the relics Varzia sells for it, and other vaulted warframes show when they were
  last in Resurgence (past rotations are only known by their warframes, so weapons don't
  show this).
- **Prime Legends.** Prime warframes and weapons permanently unvaulted by Prime Legends
  (Update 45: Tau), and their relics, are shown in cyan, with a note on their pages.
  RelicView spots them from the drop data: Prime Legends relics are the ones that drop on
  Perita, and a Prime Legends Prime has every part in one of them.
- **Game state.** A sidebar page with the live game state, with countdowns that tick
  every second, in six sub-tabs:
  - **Overview:** the daily and weekly resets, Sortie, Steel Path Honors, Maroo's Ayatan
    Treasure Hunt and the Archon Hunt; the clan's bonus planet and Simaris's target; the
    cycles of Earth, the Plains of Eidolon, Orb
    Vallis, the Cambion Drift, the Zariman (Corpus/Grineer) and Duviri (its mood); active
    events, boosters and Acolytes; the Fomorian and Razorback build-up; and the in-game
    news.
  - **Fissures:** the open Void Fissures in a collapsible section per relic tier, with
    the tier's relic beside it, and two filters: normal / Steel Path / Void Storm, and
    which relic tiers to show.
  - **Missions:** the Sortie's and Archon Hunt's missions (with the Sortie's conditions),
    alerts, invasions (each side's reward and progress), Kuva missions and Arbitration.
  - **Bounties:** the bounty boards in Cetus, Fortuna and the Necralisk (levels,
    standing, Mastery Rank and possible rewards), and the faction syndicates' missions.
    The Holdfasts, Cavia, the Hex and Fornax pick their bounties in the game itself, so
    for those it shows when the board changes and what each bounty level (or, for
    Fornax, each mission) can reward, with chances. RelicView only uses data Digital
    Extremes publishes, and DE doesn't publish those bounties. If you'd like to see them,
    ask DE to add them to the public world state. A search box finds the bounties that
    can reward something: they're highlighted and opened, with the matching rewards
    marked.
  - **Challenges:** Nightwave, the Circuit's choices, Deep and Temporal Archimedea,
    Descendia's floors, the 1999 Calendar and Conclave, each in a collapsible section.
  - **Traders:** Varzia's Prime Resurgence warframes and weapons (with pictures, linking to
    their Arsenal pages), Baro Ki'Teer, Darvo's daily deal and Teshin's rotation.

  It comes from the warframestat.us world state for PC, downloaded when the page is
  opened, every 10 minutes while it's open, and soon after something in it runs out.
  Between downloads, and offline, the cycles and resets are worked out from the last
  download.
- **Sorting.** The Arsenal and relic lists have a **Sort** dropdown: **Name**
  (alphabetical, with "Lith A2" before "Lith A10") or **Source** (Prime Legends, then
  Prime Resurgence, then standard, then vaulted, each alphabetical). The Arsenal tabs
  share one choice (and one **Hide vaulted**), and the relic list has its own.
- **Crafting resources.** Each part with a recipe lists what it takes to build (resources
  and credits). On a warframe, every part has one, and an **All parts** box under its
  name adds them up. A weapon's only recipe is its Blueprint's; for weapons built from
  other Primes, like Akbronco Prime from two Bronco Primes, it links to those too. For
  each resource it shows where to farm it: the planets whose
  enemies and containers drop it, a suggested mission (overall and among your preferred
  mission types), and the enemy most likely to drop it. For a planet resource, every
  mission on its planets drops it, so the suggestion is one of those: a Dark Sector if
  there is one, since Dark Sectors add to resource drop chance (Survival first, then the
  biggest bonus), otherwise the mission with the lowest enemy levels (Survival first).
  For other resources it's the mission reward most likely to give it, counting every
  stack size. Recipes and mission levels come from Digital Extremes' official game data
  and are refreshed weekly. There's no data on which enemies spawn in which missions, so
  planets aren't ranked and enemy drops aren't tied to missions. Click a resource to open
  its Wiki page.
- **Resources wiki.** The Wiki's **Resources** tab has a page for every crafting
  resource: where to farm it (as on Prime parts), its in-game description, the planets
  it drops on (and how rare it is there), the Dark Sectors on those planets with their
  resource bonus and enemy levels, every mission reward that gives it (chance per reward,
  each stack size and its chance, and the average amount per reward, with your preferred
  mission types in bold), every enemy that drops it, and which Prime warframe and weapon
  parts need it and how many, with links to those Primes.
- **Squad drop chances.** Every page with relic chances (Arsenal, Relics, Search) has a
  **Players** dropdown, 1 to 4 (4 by default). Chances are shown for a squad where
  everyone opens the same relic at the same refinement: each player can pick any reward
  revealed in the squad, so the chance is 1 − (1 − p)^players. A 2% Rare becomes about
  7.8% with 4 players. The choice is remembered and shared by all pages.
- **Refinement.** Next to Players, a **Refinement** dropdown (Intact, Exceptional,
  Flawless, Radiant; Intact by default) picks the refinement you open relics at. Arsenal
  pages show each relic's chance at that refinement and choose the ideal and preferred
  missions with it, since refining makes Commons less likely and Uncommons and Rares more
  likely. Relic pages list all four refinements and highlight the chosen one.
- **Mission preferences.** Check the mission types you enjoy (Survival, Capture, Defense…)
  and RelicView remembers them.
- **Search.** Look up any relic, item or mission across all drop tables.
- **Rotation help.** Hover over a mission's rotation (A, B, C or end of mission) to see
  what earns that reward in its mission type, e.g. "Survival, rotation C: at 20 minutes
  (then 40, and so on)". The Wiki's **Mission rotations** tab lists these rules for every
  mission type that drops relics, with links to the [Warframe wiki](https://wiki.warframe.com/w/Mission_Rewards)
  pages they come from. Where the wiki doesn't say what decides a rotation (some
  Assassination, Skirmish and Circuit tables), RelicView says so rather than guessing.
- **Appearance.** Rounded cards, a sidebar where each page has its own color, and
  color for emphasis throughout: relic tiers and reward rarities, enemy factions, day
  and night, drop chances, prices, the ideal and preferred missions, vaulted items, and
  countdowns that turn orange in their last hour. Switch between dark and light mode in
  Settings → Appearance, where every one of these colors (42 in all, from the page
  background to each faction) can be changed with a color picker or a hex code (e.g.
  `#F2C254`). Each has a built-in color for dark and for light mode; **Reset** goes back
  to it, and **Reset all colors** resets them all. Wide windows show the Game state's
  Overview, Missions and Traders tabs in two columns.
- **Back and Forward.** Like a web browser, RelicView remembers where you've been: every
  page, sub-tab and selected Prime, relic or resource. Go back and forward with the
  arrows at the top of the sidebar, **Alt+←** and **Alt+→**, your mouse's side buttons,
  or a keyboard's Back and Forward keys. Settings → Layout sets how many places it
  remembers (50 by default, up to 500).
- **Layout.** Choose in Settings whether expandable sections (a part's relic list, a
  relic's "Where to farm", the Game state sections) start opened or closed. Open
  sections show more at a glance; closed ones keep long pages short. Each section
  remembers whether you left it open or closed, also after a restart; **Reset sections**
  in Settings forgets that, so they all start the way the setting says again.
- **Pictures.** Each Arsenal page shows the warframe's or weapon's picture at the top,
  and parts and relics have their in-game icons (relic icons match the chosen refinement). The
  pictures are downloaded the first time they're shown and kept locally.
- **Works offline.** Drop tables are kept locally and refreshed automatically when
  Digital Extremes publishes new ones. The last Prime Resurgence rotation is cached too,
  and checked again when it ends.

### How "best" is decided

Missions are ranked by the chance that a single mission reward gets you the part: the
chance the reward is the relic, times the chance of the part when the relic is opened
Intact. Ties go to the faster reward: end of mission first, then rotation A, B, C.
Hover over a result in the app to see the breakdown and what the rotation takes.

A non-Prime's parts are ranked by their own chance: per reward for missions, bounty
stages and the like, per kill for an enemy. Ties go to the earlier rotation.

Not yet included: how long each rotation takes, and event-only nodes.

## Safe to use alongside the game

RelicView **does not interact with Warframe in any way**:

- It never reads, writes or scans game files, logs, memory or network traffic.
- It doesn't need the game installed, and it doesn't use a Warframe account or login.
- It only downloads Digital Extremes' public drop tables, the public Prime Resurgence
  stock, the public live game state (fissures, cycles, bounties and so on) and item
  pictures, through the community-run [warframestat.us](https://warframestat.us)
  services (`drops.`, `api.` and `cdn.warframestat.us`, whose pictures are served from
  the [warframe-items](https://github.com/WFCD/warframe-items) project on GitHub), and
  crafting recipes from Digital Extremes' own public game data export
  (`origin.warframe.com` and `content.warframe.com`). The only other connection is the
  check for a new version of RelicView on GitHub (`api.github.com`, and `github.com` for
  the download), which can be turned off. Everything goes over HTTPS, with limits on
  how much data it accepts.

## Getting started

Download the latest release from the
[Releases page](https://github.com/growsay-dev/relicview/releases/latest):

- **Windows:** run `RelicView-<version>-setup.exe`. It installs for your user only (no admin
  rights needed), adds a Start menu shortcut, and can add `relicview-cli` to your PATH.
  Prefer no installer? Unzip `RelicView-<version>-windows-x86_64.zip` and run
  `relicview.exe`. This portable version keeps its settings and data in its own folder.
- **Linux** (x86_64, glibc 2.35 or newer: Ubuntu 22.04, Debian 12, Fedora 36 and later):
  extract `RelicView-<version>-linux-x86_64.tar.gz` and run `./install.sh`, which installs
  to `~/.local` without root (`./install.sh --uninstall` removes it). Or just run
  `./relicview` from the extracted folder.

The release notes explain the Windows SmartScreen warning and how to check your download
against `SHA256SUMS`.

### Updates

With **Settings → Updates → Check for updates at startup** on (the default), RelicView
checks GitHub for a new release every time it starts. When there is one, it shows what's
new and asks: **Update and restart** installs it, **Not now** leaves it for next time. Turn
off **Ask before installing** to have new versions installed right away instead. The update
is a clean reinstall: the Windows installer runs the old version's uninstaller first, and
on Linux `install.sh` removes the old files first. Your settings and downloaded data are
kept, and on Windows so are your PATH and desktop shortcut choices. Every download is
checked against the release's `SHA256SUMS` before it's installed. **Check for a new
version** in the same section checks right away and asks before installing.

Only copies installed with the Windows installer or with `install.sh` update themselves.
The portable Windows zip and a Linux copy run from its extracted folder show a link to
the release page instead.

Start RelicView from your app menu, or from a terminal to open it straight on a warframe
or weapon: `relicview --warframe "volt prime"` or `relicview --weapon braton`. Names
ignore case, and a Prime needs its " Prime": `--warframe volt` opens the non-Prime Volt.

On first launch RelicView downloads the drop tables (a few seconds). Then:

1. Open **Settings** and check the mission types you like to run.
2. Open **Arsenal** and pick a warframe or weapon, or **Relics** and pick a relic.

When Warframe has had a major or minor patch (not a hotfix) since your version of RelicView
was built, non-Prime warframes and weapons and the resource pages say that their
information may not be up to date.

The sidebar collapses to icons with the ☰ button at its top; the icons still switch
pages, and the choice is remembered.

### Reporting a bug

Settings > **Report a bug** opens a new GitHub issue in your browser, with your
RelicView version and system already filled in (nothing is sent until you submit it).
**See reported bugs** opens the [issues page](https://github.com/growsay-dev/relicview/issues).

### Command line

`relicview-cli` gives the same information in a terminal. Results go to stdout and
messages to stderr, so it can be piped (`--json` for machine-readable output).

```
relicview-cli warframe "volt prime"      # parts, relics, ideal and preferred missions
relicview-cli warframe "volt prime" --refinement radiant --players 1   # override saved choices
relicview-cli warframe "volt prime" --json
relicview-cli warframe ash               # a non-Prime: where each part drops
relicview-cli warframes --farmable       # list warframes (omit --farmable to include vaulted Primes and those with no drop data)
relicview-cli weapon "nami skyla prime"  # the same for a weapon (--json, --players too)
relicview-cli weapons --kind melee       # list weapons (primary, secondary, melee; all if omitted)
relicview-cli relic "Axi A6"             # relic contents and where to farm it
relicview-cli relics --farmable          # list relics (omit --farmable to include vaulted)
relicview-cli resurgence                 # current Prime Resurgence rotation (--json too)
relicview-cli resources                  # list crafting resources
relicview-cli resource neurodes          # where a resource drops and what needs it (--json too)
relicview-cli relic "Axi A6" --players 1 # chances for one relic opened solo (1-4)
relicview-cli prefs set survival capture # preferred mission types (prefs show / clear)
relicview-cli prefs players 4            # default squad size for relic chances
relicview-cli prefs refinement radiant   # default refinement for Arsenal plans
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
   - Portable Windows zip: `config\config.toml` next to `relicview.exe`
3. Environment variables: `RELICVIEW_<SECTION>__<KEY>`, e.g. `RELICVIEW_API__TIMEOUT_SECS=30`
4. Command-line flags: `--config FILE`, `--set section.key=value`, and for the app
   `--width`, `--height`, `--x`, `--y`, `--maximized`, `--warframe NAME`, `--weapon NAME`,
   `--relic NAME`, `--resource NAME`

Your preferences (mission types, sidebar state, Hide vaulted, theme and colors, layout, history size), the downloaded drop tables and the
cached Prime Resurgence rotation are stored in a local SQLite database:

- Linux: `~/.local/share/relicview/relicview.db`
- Windows: `%APPDATA%\relicview\data\relicview.db`
- Portable Windows zip: `data\relicview.db` next to `relicview.exe`

The portable zip keeps everything in its own folder, so it can live on a USB stick and
leaves nothing behind when the folder is deleted. The first time it runs, it copies any
settings and data already in `%APPDATA%\relicview`, from an installed copy or an older
zip. If its folder can't be written to (for example inside `Program Files`), it uses
`%APPDATA%\relicview` instead.

Downloaded pictures are kept next to it, in an `images` folder. Deleting that folder is
safe: pictures are downloaded again when needed.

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

The drop data, crafting recipes and game images RelicView downloads (warframe and
weapon pictures, part, relic and resource icons) belong to Digital Extremes and are not
covered by this license. They are not included in this repository or in RelicView's
releases: the app downloads them when needed.

The list of which planets drop each resource follows the "Resources by planet" table on
the community [Warframe wiki](https://wiki.warframe.com/w/Resources), and the Dark
Sector resource bonuses follow its [Dark Sectors](https://wiki.warframe.com/w/Dark_Sector)
page.

Market prices come from the warframestat.us item data
([warframe-items](https://github.com/WFCD/warframe-items)), which takes them from the
[Warframe wiki](https://wiki.warframe.com), licensed under
[CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/).

## Disclaimer

RelicView is an unofficial, fan-made tool. It is not affiliated with, endorsed by,
sponsored by or approved by Digital Extremes Ltd. Warframe and the Warframe logo are
registered trademarks of Digital Extremes Ltd. All game content, data and images belong
to their respective owners. Game images are shown for identification only, under Digital
Extremes' [Content Policy](https://www.warframe.com/contentpolicy); RelicView is free and
non-commercial.
