<!--
Template for the GitHub release description. The release workflow fills in VERSION and
drops this comment; fill in "What's new" when reviewing the draft release.
-->

## What's new

- …

## Downloads

| File | For |
|---|---|
| `RelicView-VERSION-setup.exe` | Windows installer: the app, the `relicview-cli` command-line tool, and an optional PATH entry. Installs for your user only, no admin rights needed. |
| `RelicView-VERSION-windows-x86_64.zip` | Portable Windows version: unzip and run `relicview.exe` (or `relicview-cli.exe` in a terminal). It keeps its settings and data in its own folder, and doesn't update itself. |
| `RelicView-VERSION-linux-x86_64.tar.gz` | Linux (x86_64, glibc 2.35 or newer: Ubuntu 22.04, Debian 12, Fedora 36 and later): extract and run `./install.sh`, or run `./relicview` directly. |
| `SHA256SUMS` | Checksums for the files above. |

## Security

- **Windows SmartScreen warning.** The Windows files aren't code-signed (signing
  certificates cost money), so the first time you run them Windows may say "Windows
  protected your PC". Choose **More info → Run anyway** if the file came from this
  release page. Don't run copies of RelicView downloaded from anywhere else.
- **Check your download.** Compare the file's checksum with `SHA256SUMS`:
  - Windows (PowerShell): `Get-FileHash .\RelicView-VERSION-setup.exe`
  - Linux: `sha256sum -c SHA256SUMS --ignore-missing`
- **What RelicView does and doesn't do.** It never reads, writes or scans Warframe's game
  files, memory or network traffic, and needs no Warframe account. It only downloads the
  public drop tables, Prime Resurgence data, the live game state and item pictures from
  the community
  [warframestat.us](https://warframestat.us) services, and crafting recipes from
  Digital Extremes' own public game data export, over HTTPS only, with limits on how
  much data it accepts. It also checks this repository's GitHub releases for a new
  version and asks before installing it (both can be turned off under Settings →
  Updates). Updates are checked against
  `SHA256SUMS` before they're installed. Your settings and the downloaded data stay on
  your computer.
- **No admin rights.** Both installers install for the current user only. The Windows
  installer only adds RelicView's folder to *your* PATH if you check that option, and
  removes exactly that entry when uninstalled.
- **Reporting a problem.** If you find a security issue, please open an issue on this
  repository (without exploit details) or contact the maintainer through GitHub.

RelicView is an unofficial fan project and isn't affiliated with or endorsed by Digital
Extremes Ltd. Warframe is a trademark of Digital Extremes Ltd.
