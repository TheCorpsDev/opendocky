#!/usr/bin/env python3
"""Scrive latest.json, il file che l'app installata legge per sapere se c'è una versione nuova.

Uso: latest-json.py <versione> <file .sig dell'installer>
"""
import datetime
import json
import pathlib
import sys

version, signature = sys.argv[1], pathlib.Path(sys.argv[2]).read_text().strip()
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
# l'indirizzo è quello della versione precisa: la firma vale solo per quel file
url = f"https://github.com/TheCorpsDev/opendocky/releases/download/v{version}/OpenDocky-installa.exe"
platform = {"signature": signature, "url": url}
print(json.dumps({"version": version, "pub_date": now, "platforms": {"windows-x86_64": platform}}, indent=2))
