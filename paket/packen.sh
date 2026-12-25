#!/usr/bin/env bash
# Packt die gebauten Programme zu einer Datei zum Herunterladen.
#
# Aufruf:   paket/packen.sh windows|linux [PROGRAMME] [LIZENZEN]
# Vorher:   cargo build --release --locked   und   paket/lizenzen.sh
# Ergebnis: target/pakete/<Name>-<Version>-<System>-x64.zip (Linux: .tar.gz)
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=paket/angaben.sh
source paket/angaben.sh

system="${1:-}"
programme="${2:-target/release}"
lizenzen="${3:-target/lizenzen}"

case "$system" in
    windows) exe=".exe" ;;
    linux) exe="" ;;
    *) echo "Aufruf: paket/packen.sh windows|linux [PROGRAMME] [LIZENZEN]" >&2; exit 1 ;;
esac

ordner="$DATEI-$VERSION-$system-x64"
ziel="target/pakete/$ordner"
rm -rf "$ziel" "$ziel.zip" "$ziel.tar.gz"
mkdir -p "$ziel"

cp "$programme/elektrocad-app$exe" "$ziel/$DATEI$exe"
cp "$programme/ecad$exe" "$programme/ecad-mcp$exe" "$ziel/"
cp -R "$lizenzen" "$ziel/Lizenzen"
einsetzen "paket/LIESMICH-$system.txt" > "$ziel/LIESMICH.txt"

if [ "$system" = windows ]; then
    sed -i 's/$/\r/' "$ziel/LIESMICH.txt" # Zeilenenden wie unter Windows üblich
    (cd target/pakete && 7z a -tzip -mx=9 -bso0 "$ordner.zip" "$ordner")
    echo "Fertig: $ziel.zip"
else
    tar --owner=0 --group=0 -C target/pakete -czf "$ziel.tar.gz" "$ordner"
    echo "Fertig: $ziel.tar.gz"
fi
