#!/usr/bin/env bash
# Install RelicView for the current user (no root): binaries in ~/.local/bin,
# launcher and icon under ~/.local/share. Run with --uninstall to remove them.
set -euo pipefail
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor"

if [[ ${1:-} == --uninstall ]]; then
  rm -f "$bin/relicview" "$bin/relicview-cli" "$apps/relicview.desktop" \
        "$icons/256x256/apps/relicview.png" "$icons/scalable/apps/relicview.svg"
  echo "Removed. User data in ~/.config/relicview and ~/.local/share/relicview was kept."
  exit 0
fi

install -Dm755 relicview relicview-cli -t "$bin"
install -Dm644 relicview.desktop -t "$apps"
install -Dm644 relicview.png "$icons/256x256/apps/relicview.png"
install -Dm644 relicview.svg "$icons/scalable/apps/relicview.svg"
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" || true
echo "Installed to $bin. Make sure it is on your PATH."
