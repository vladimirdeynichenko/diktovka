#!/usr/bin/env bash
# Собирает dist/Diktovka-<версия>-linux-<архитектура>.tar.gz
set -euo pipefail
cd "$(dirname "$0")/../.."
bash scripts/models.sh
cargo build --release
bin=${CARGO_TARGET_DIR:-target}/release/diktovka
name=Diktovka-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)-linux-$(uname -m)
stage=dist/$name
rm -rf "$stage" && mkdir -p "$stage"
install -m 755 "$bin" scripts/linux/install.sh scripts/linux/uninstall.sh "$stage/"
"$bin" --write-icon "$stage/diktovka.png"
cp -R models LICENSE scripts/linux/*.desktop "$stage/"
python3 scripts/licenses.py "$(uname -m)-unknown-linux-gnu" "$stage/THIRD-PARTY-LICENSES.txt"
tar -C dist -czf "dist/$name.tar.gz" "$name"
echo "dist/$name.tar.gz"
