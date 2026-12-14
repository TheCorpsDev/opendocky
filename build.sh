#!/usr/bin/env bash
# Compila OpenDocky per Windows da Linux/WSL (Rust, Zig e cargo-zigbuild, come probe/build.sh).
# Risultato: dist/windows/opendocky.exe e confronto.bat
set -euo pipefail
cd "$(dirname "$0")"

export PATH="$HOME/.cargo/bin:$HOME/.local/zig:$PATH"

cargo test -q -p opendocky-core -p opendocky-apps -p opendocky-actions
cargo zigbuild --release --target x86_64-pc-windows-gnu -p opendocky
mkdir -p dist/windows
cp target/x86_64-pc-windows-gnu/release/opendocky.exe scripts/confronto.bat dist/windows/
echo "dist/windows/"
