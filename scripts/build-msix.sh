#!/usr/bin/env bash
# Prepara il pacchetto per il Microsoft Store (MSIX) con lo stesso programma dell'installer.
# Prima va lanciato scripts/build-windows.sh. Da WSL; su Windows serve il Windows SDK (makeappx).
#
#   ./scripts/build-msix.sh         dist/windows/OpenDocky.msix, da caricare su Partner Center
#   ./scripts/build-msix.sh --dev   lo stesso con un'identità di prova
#
# Il pacchetto non è firmato: lo firma lo Store. La cartella da cui nasce resta in
# %USERPROFILE%\opendocky-build\msix e, con la Modalità sviluppatore, si prova senza firma:
#   Add-AppxPackage -Register $env:USERPROFILE\opendocky-build\msix\AppxManifest.xml
set -euo pipefail
cd "$(dirname "$0")/.."

identity=packaging/msix/identity.env
[ "${1:-}" = "--dev" ] && identity=packaging/msix/identity.dev.env
if [ ! -f "$identity" ]; then
  echo "manca $identity, con i valori di Partner Center: vedi docs/STORE.md" >&2
  exit 1
fi
# shellcheck disable=SC1090
source "$identity"

exe=dist/windows/opendocky-app.exe
version=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' app/src-tauri/tauri.conf.json)
built=$(powershell.exe -NoProfile -Command "(Get-Item '$(wslpath -w "$exe")').VersionInfo.ProductVersion" | tr -d '\r')
if [ "$built" != "$version" ]; then
  echo "$exe è la $built, non la $version: lancia prima scripts/build-windows.sh" >&2
  exit 1
fi

win_home=$(cd /mnt/c && cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')
stage="$(wslpath "$win_home")/opendocky-build/msix"
sdk=$(ls -d "/mnt/c/Program Files (x86)/Windows Kits/10/bin/"10.*/x64 | sort -V | tail -n 1)

rm -rf "$stage"
mkdir -p "$stage"
cp "$exe" LICENSE "$stage/"
cp -r packaging/msix/Assets "$stage/"
# la quarta cifra è riservata allo Store
sed -e "s|{{NAME}}|$NAME|" -e "s|{{PUBLISHER}}|$PUBLISHER|" -e "s|{{PUBLISHER_NAME}}|$PUBLISHER_NAME|" \
  -e "s|{{DISPLAY_NAME}}|$DISPLAY_NAME|" -e "s|{{VERSION}}|$version.0|" \
  packaging/msix/AppxManifest.xml > "$stage/AppxManifest.xml"

# l'indice delle icone nelle varie misure; la sua configurazione resta fuori dal pacchetto
config="$(dirname "$stage")/priconfig.xml"
"$sdk/makepri.exe" createconfig /cf "$(wslpath -w "$config")" /dq en-US /pv 10.0.0 /o > /dev/null
# tutte le misure in un indice solo: quelli separati servono solo ai pacchetti divisi in più file
sed -i '/<packaging>/,/<\/packaging>/d' "$config"
"$sdk/makepri.exe" new /pr "$(wslpath -w "$stage")" /cf "$(wslpath -w "$config")" \
  /mn "$(wslpath -w "$stage/AppxManifest.xml")" /of "$(wslpath -w "$stage/resources.pri")" /o > /dev/null
"$sdk/makeappx.exe" pack /d "$(wslpath -w "$stage")" /p "$(wslpath -w dist/windows/OpenDocky.msix)" /o | tail -n 1
echo "dist/windows/OpenDocky.msix ($version.0, $NAME)"
