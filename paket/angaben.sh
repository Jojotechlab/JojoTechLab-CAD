# shellcheck shell=bash
# Gemeinsame Angaben für den Paketbau. Wird von den anderen Skripten geladen.

# So heißt das Programm im Paket und im Release. Nur hier ändern.
NAME="JojoTechLab CAD"  # in Texten
DATEI="JojoTechLab-CAD" # in Dateinamen, ohne Leerzeichen
REPO="https://github.com/Jojotechlab/JojoTechLab-CAD"

# Versionsnummer aus Cargo.toml, z. B. 1.0.0-beta.1
VERSION="$(cargo pkgid --locked -p elektrocad-app)"
VERSION="${VERSION##*[#@]}"

# Gibt eine Textdatei aus und setzt dabei die Angaben ein ({datei} = klein geschrieben).
einsetzen() {
    sed -e 's/\r$//' -e "s/{NAME}/$NAME/g" -e "s/{DATEI}/$DATEI/g" -e "s/{datei}/${DATEI,,}/g" \
        -e "s/{VERSION}/$VERSION/g" -e "s|{REPO}|$REPO|g" "$1"
}
