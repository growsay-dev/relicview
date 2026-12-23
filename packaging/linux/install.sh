#!/usr/bin/env bash
# Install RelicView for the current user (no root): binaries in ~/.local/bin,
# launcher and icon under ~/.local/share. Run with --uninstall to remove them.
#
# Installing over an earlier version is a clean reinstall: the old files are removed
# first. Settings and data in ~/.config/relicview and ~/.local/share/relicview are kept.
# RelicView's updater runs this script from a newly downloaded release.
set -euo pipefail
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor"

remove_installed_files() {
  rm -f "$bin/relicview" "$bin/relicview-cli" "$apps/relicview.desktop" \
        "$icons/256x256/apps/relicview.png" "$icons/scalable/apps/relicview.svg"
}

if [[ ${1:-} == --uninstall ]]; then
  remove_installed_files
  echo "Removed. User data in ~/.config/relicview and ~/.local/share/relicview was kept."
  exit 0
fi

# Removing (rather than overwriting) also lets a running RelicView keep its old binary
# until it exits.
remove_installed_files

install -Dm755 relicview relicview-cli -t "$bin"
install -Dm644 relicview.desktop -t "$apps"
install -Dm644 relicview.png "$icons/256x256/apps/relicview.png"
install -Dm644 relicview.svg "$icons/scalable/apps/relicview.svg"
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" || true
echo "Installed to $bin. Make sure it is on your PATH."
