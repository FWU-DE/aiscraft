#!/bin/sh
# Baut alle Bildschirme ohne Fenster: FigCraft-Datei und PNGs.
set -e
cd "$(dirname "$0")"
R="$PWD"
PYTHONDONTWRITEBYTECODE=1 python3 build/ansichten.py
"${FIGCRAFT_CLI:-$HOME/.local/bin/figcraft-cli}" run build/script.json --out ansichten.figcraft --automation-read-root "$R" --automation-write-root "$R" > build/log.txt
grep -v '"ok":true' build/log.txt || true
rm -f build/script.json build/log.txt
