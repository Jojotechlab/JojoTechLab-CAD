#!/usr/bin/env bash
# Macht aus icon.svg die Bilder fürs Programm: icon.png (Fenster) und icon.ico (Windows).
# Nur nötig, wenn sich icon.svg ändert. Danach alle drei Dateien einchecken.
#
# Braucht: rsvg-convert und ImageMagick (sudo apt install librsvg2-bin imagemagick)
set -euo pipefail
cd "$(dirname "$0")"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

bilder=()
for g in 16 20 24 32 40 48 64 256; do # Windows sucht sich die passende Größe aus
    rsvg-convert -w "$g" -h "$g" icon.svg -o "$tmp/$g.png"
    bilder+=("$tmp/$g.png")
done

cp "$tmp/256.png" icon.png
convert "${bilder[@]}" icon.ico
