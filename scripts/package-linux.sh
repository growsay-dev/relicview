#!/usr/bin/env bash
# Build the Linux release and package it as a tarball with an install script.
# Output: dist/RelicView-<version>-linux-x86_64.tar.gz
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="relicview-gui"))')
name="RelicView-$version-linux-x86_64"
stage="target/package/$name"

cargo build --release --workspace
rm -rf "$stage" && mkdir -p "$stage" dist
cp target/release/relicview target/release/relicview-cli "$stage/"
cp packaging/linux/relicview.desktop packaging/linux/install.sh LICENSE-MIT LICENSE-APACHE "$stage/"
cp assets/icon-256.png "$stage/relicview.png"
cp assets/icon.svg "$stage/relicview.svg"
tar -C target/package -czf "dist/$name.tar.gz" "$name"
ls -lh "dist/$name.tar.gz"
