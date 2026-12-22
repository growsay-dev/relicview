#!/usr/bin/env bash
# Cross-build the Windows release and package it as an installer and a portable zip.
# Needs: rustup target x86_64-pc-windows-gnu, mingw-w64-gcc, nsis (makensis).
# Output: dist/RelicView-<version>-setup.exe and dist/RelicView-<version>-windows-x86_64.zip
set -euo pipefail
cd "$(dirname "$0")/.."

target=x86_64-pc-windows-gnu
version=$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="relicview-gui"))')
bindir="$PWD/target/$target/release"
mkdir -p dist

cargo build --release --workspace --target "$target"

makensis -V2 -DVERSION="$version" -DBINDIR="$bindir" \
  -DOUTFILE="$PWD/dist/RelicView-$version-setup.exe" packaging/windows/installer.nsi

python3 -I - "$bindir" "dist/RelicView-$version-windows-x86_64.zip" "$version" <<'PY'
import sys, zipfile
bindir, out, version = sys.argv[1:]
root = f"RelicView-{version}/"
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for exe in ("relicview.exe", "relicview-cli.exe"):
        z.write(f"{bindir}/{exe}", root + exe)
    for doc in ("LICENSE-MIT", "LICENSE-APACHE"):
        z.write(doc, root + doc)
PY

ls -lh dist/*"$version"*
