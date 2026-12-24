#!/usr/bin/env bash
# Compila l'app con la finestra (Tauri) usando Rust e gli strumenti Microsoft di Windows,
# lanciati da WSL. I sorgenti vengono copiati in %USERPROFILE%\opendocky-build.
# Requisiti su Windows: Rust (rustup, MSVC), Build Tools, WebView2, Node.
# Risultato in dist/windows: opendocky-app.exe (da usare così com'è) e OpenDocky-installa.exe (installer;
# la prima volta Tauri scarica NSIS).
# Con la chiave di firma in %USERPROFILE%\.tauri\opendocky.key firma l'installer e scrive anche
# latest.json: i due file da caricare in una versione su GitHub perché le app installate si aggiornino.
set -euo pipefail
cd "$(dirname "$0")/.."

win_home=$(cd /mnt/c && cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')
dest="$(wslpath "$win_home")/opendocky-build"

mkdir -p "$dest" dist/windows
# --delete non tocca le cartelle escluse: node_modules e target restano e velocizzano, msix può essere
# il pacchetto in prova (build-msix.sh)
rsync -a --delete --exclude .git --exclude target --exclude node_modules --exclude dist \
  --exclude probe --exclude 'app/src-tauri/gen' --exclude /msix --exclude /priconfig.xml ./ "$dest/"

rm -f "$dest"/target/release/bundle/nsis/*.sig dist/windows/latest.json

(cd /mnt/c && powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "
  \$env:Path += ';' + \$env:USERPROFILE + '\\.cargo\\bin'
  Set-Location '$win_home\\opendocky-build\\app'
  npm ci --no-audit --no-fund
  if (\$LASTEXITCODE) { exit \$LASTEXITCODE }
  \$key = \$env:USERPROFILE + '\\.tauri\\opendocky.key'
  \$sign = @()
  if (Test-Path \$key) {
    \$env:TAURI_SIGNING_PRIVATE_KEY = \$key
    # la chiave non ha password: con CI Tauri non la chiede
    \$env:CI = 'true'
    \$sign = '--config', 'src-tauri/tauri.firma.conf.json'
  }
  npx tauri build @sign
  exit \$LASTEXITCODE
")

cp "$dest/target/release/opendocky-app.exe" dist/windows/
version=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' app/src-tauri/tauri.conf.json)
cp "$dest/target/release/bundle/nsis/OpenDocky_${version}_x64-setup.exe" dist/windows/OpenDocky-installa.exe
echo "dist/windows/opendocky-app.exe e OpenDocky-installa.exe"

sig="$dest/target/release/bundle/nsis/OpenDocky_${version}_x64-setup.exe.sig"
if [ -f "$sig" ]; then
  python3 scripts/latest-json.py "$version" "$sig" > dist/windows/latest.json
  echo "dist/windows/latest.json (per pubblicare: versione v$version con questi due file)"
fi
