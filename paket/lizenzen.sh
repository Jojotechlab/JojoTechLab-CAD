#!/usr/bin/env bash
# Sammelt die Lizenztexte, die in jedes fertige Paket gehören.
#
# Aufruf:  paket/lizenzen.sh [ZIEL]      (Standard: target/lizenzen)
# Braucht: jq und cargo-about (cargo install --locked --features cli cargo-about)
set -euo pipefail
cd "$(dirname "$0")/.."

ziel="${1:-target/lizenzen}"
rm -rf "$ziel"
mkdir -p "$ziel/Schriften"

# Ordner, in dem cargo den Quellcode eines Bausteins abgelegt hat
quelle() {
    local manifest
    manifest="$(cargo metadata --locked --format-version 1 |
        jq -er --arg name "$1" '[.packages[] | select(.name == $name)][0].manifest_path')"
    dirname "$manifest"
}

# Unser Programm
cp LICENSE "$ziel/GPL-3.0.txt"

# Rust-Bausteine. Bricht ab, wenn eine Lizenz nicht in about.toml steht.
cargo about generate --workspace --locked --fail \
    --config paket/about.toml --output-file "$ziel/Fremde-Bausteine.html" paket/lizenzen.hbs

# Diese Texte findet cargo-about nicht alle: Schriften und Fenster-Protokoll von KDE
cp "$(quelle epaint_default_fonts)"/fonts/*.txt "$ziel/Schriften/"
cp "$(quelle wayland-protocols-plasma)/plasma-wayland-protocols/LICENSES/LGPL-2.1-or-later.txt" \
    "$ziel/KDE-Wayland-LGPL-2.1.txt"

# Standardbibliothek von Rust
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$ziel/Rust-Standardbibliothek.html"

echo "Lizenztexte liegen in $ziel"
