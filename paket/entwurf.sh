#!/usr/bin/env bash
# Legt bei GitHub einen Release-ENTWURF mit den Paketen an. Einen alten Entwurf
# derselben Version ersetzt er, so passen Name, Text und Dateien immer zusammen.
# Text ändern: paket/release-text.md (nicht im Entwurf, das ginge verloren).
# Veröffentlicht wird hier nie etwas.
#
# Läuft bei GitHub Actions und braucht gh, GH_TOKEN und GITHUB_SHA.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=paket/angaben.sh
source paket/angaben.sh

tag="v$VERSION"
case "$(gh release view "$tag" --json isDraft --jq .isDraft 2> /dev/null || true)" in
    true) gh release delete "$tag" --yes ;;
    false)
        echo "::warning::Version $VERSION ist schon veröffentlicht. Für neue Pakete zuerst die Nummer in Cargo.toml erhöhen."
        exit 0
        ;;
esac

art=(--draft)
[[ "$VERSION" != *-* ]] || art+=(--prerelease) # z. B. 1.0.0-beta.1
einsetzen paket/release-text.md |
    gh release create "$tag" target/pakete/*-x64.* "${art[@]}" \
        --target "$GITHUB_SHA" --title "$NAME $VERSION" --notes-file -
