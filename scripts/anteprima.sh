#!/usr/bin/env bash
# Crea dist/anteprima.html: il mockup con la struttura HTML completa,
# da aprire con doppio clic nel browser (il sorgente è scritto per gli artifact di Claude).
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p dist
{
  echo '<!doctype html><html lang="it"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"></head><body>'
  cat opendocky.html
  echo '</body></html>'
} > dist/anteprima.html
echo "dist/anteprima.html"
