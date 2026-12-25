#!/usr/bin/env bash
# Probiert ein fertiges Paket aus, so wie jemand, der es herunterlädt:
# entpacken, alles da?, Kommandozeile, MCP-Server, Fenster öffnen.
#
# Aufruf: paket/probe.sh DATEI     (ohne Bildschirm: xvfb-run -a paket/probe.sh DATEI)
set -euo pipefail

fehler() { echo "FEHLER: $1" >&2; exit 1; }

paket="$(realpath "$1")"
tmp="$(mktemp -d)"
trap 'cd /; rm -rf "$tmp" || true' EXIT
cd "$tmp"

case "$paket" in
    *.zip) exe=".exe"; 7z x -bso0 "$paket" ;;
    *) exe=""; tar xzf "$paket" ;;
esac
ordner="$(ls)"
name="${ordner%%-[0-9]*}" # alles vor der Versionsnummer
cd "$ordner"

for datei in LIESMICH.txt Lizenzen/{GPL-3.0.txt,Fremde-Bausteine.html,Rust-Standardbibliothek.html} \
    Lizenzen/Schriften/{Hack-Regular,OFL,UFL}.txt; do
    [ -s "$datei" ] || fehler "$datei fehlt im Paket"
done

# Unter Windows darf kein Zusatz-Paket von Microsoft nötig sein
if [ -n "$exe" ] && LC_ALL=C grep -ailE 'vcruntime140|msvcp140' ./*.exe; then
    fehler "braucht die Visual-C++-Laufzeit, die nicht auf jedem PC ist"
fi
if [ -n "$exe" ] && ! 7z l "$name.exe" | grep ICON > /dev/null; then
    fehler "$name.exe hat kein Programm-Symbol"
fi

echo "Kommandozeile: Beispielplan anlegen, prüfen, als PDF ausgeben"
"./ecad$exe" neu plan.json
"./ecad$exe" pruefen plan.json
"./ecad$exe" pdf plan.json plan.pdf
[ -s plan.pdf ] || fehler "kein PDF entstanden"

echo "MCP-Server: antwortet er?"
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' |
    "./ecad-mcp$exe" --ordner . | grep -q '"serverInfo"' || fehler "ecad-mcp antwortet nicht"

echo "Fenster: Läuft das Programm nach 10 Sekunden noch?"
export ELEKTROCAD_VORLAGEN="$tmp/einstellungen/vorlagen" # eigene Einstellungen nicht anfassen
[ -z "${GRAFIK_DLLS:-}" ] || cp "$GRAFIK_DLLS"/*.dll .      # Testrechner ohne Grafikkarte
"./$name$exe" &
pid=$!
sleep 10
kill "$pid" 2> /dev/null || fehler "$name$exe hat sich selbst beendet"
wait "$pid" 2> /dev/null || true

echo "Alles in Ordnung: $(basename "$paket")"
