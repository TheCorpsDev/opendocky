#!/usr/bin/env bash
# Compila il programma di prova per Windows da Linux/WSL (senza permessi di amministratore).
# Requisiti, installati nella cartella utente:
#   - Rust con il target x86_64-pc-windows-gnu    (rustup target add x86_64-pc-windows-gnu)
#   - Zig (come linker)                           (~/.local/zig)
#   - cargo-zigbuild                              (cargo install cargo-zigbuild --locked)
# Risultato: probe/dist/opendocky-probe.exe
set -euo pipefail
cd "$(dirname "$0")"

export PATH="$HOME/.cargo/bin:$HOME/.local/zig:$PATH"

cargo zigbuild --release --target x86_64-pc-windows-gnu
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/opendocky-probe.exe dist/
echo "probe/dist/opendocky-probe.exe"
