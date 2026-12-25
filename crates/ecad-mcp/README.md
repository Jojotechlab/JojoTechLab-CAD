# ecad-mcp – MCP-Server für JojoTechLab CAD

Damit können **Claude Desktop** und **Claude Code** JojoTechLab-CAD-Pläne
lesen, prüfen und ändern.

```
Claude ──MCP (stdio, JSON-RPC)──▶ ecad-mcp ──▶ ecad (CLI-Bibliothek) ──▶ plan.json
```

## Werkzeuge

| Werkzeug | Zweck |
|---|---|
| `befehle_finden` | Alle Befehle durchsuchen (lesen, ändern, Datenbank) |
| `befehl_ausfuehren` | Einen Befehl ausführen, mit `probe` nur testen |
| `stapel` | Mehrere Änderungen: alle oder keine (bei Fehler zurück) |
| `plan_ansehen` | Übersicht + Prüfung als JSON |
| `plan_datei_lesen` | Ganzen Plan als JSON holen |
| `plan_datei_schreiben` | Ganzen Plan speichern (nur gültige Pläne) |
| `plan_bearbeiten` | Bauteile setzen, Leitungen ziehen, Schienen, Blätter, verschieben, drehen, löschen (alle oder keine) |
| `symbole_finden` | Symbole aus Plan und Bibliothek mit Pins |
| `blatt_lesen` | Ein Blatt mit Pin-Positionen in mm |
| `blatt_bild` | Ein Blatt als PNG-Bild (Claude sieht den Plan) |

Beispiel `plan_bearbeiten`:

```json
{"datei": "plan.json", "aktionen": [
  {"tun": "bauteil_setzen", "blatt": 1, "symbol": "spule", "x": 60, "y": 130},
  {"tun": "leitung_ziehen", "blatt": 1, "von": {"schiene": "24V+"}, "nach": "-K1:A1"}
]}
```

## Schalter „MCP an/aus“

Im Editor unten in der Statuszeile: **MCP: an** / **MCP: aus**.

- Aus = neben dem Plan liegt `plan.json.mcp-aus`
- Dann kann Claude den Plan nur lesen, und der Editor lädt nichts von außen neu

## Bauen

```
cargo build --release -p ecad-mcp
```

Programm: `target/release/ecad-mcp` (Windows: `ecad-mcp.exe`).

Im fertigen Paket zum Herunterladen liegt es schon neben JojoTechLab CAD.

## Einrichten

**Wichtig:** `--ordner` angeben. Dann darf Claude nur Dateien in diesem
Ordner lesen und schreiben.

### Claude Code

```
claude mcp add jojotechlab-cad -- /pfad/zu/ecad-mcp --ordner /pfad/zu/plaenen
```

### Claude Desktop

Datei `claude_desktop_config.json` (Einstellungen → Entwickler → Konfiguration bearbeiten):

```json
{
  "mcpServers": {
    "jojotechlab-cad": {
      "command": "C:\\Users\\NAME\\Desktop\\JojoTechLab-CAD\\target\\release\\ecad-mcp.exe",
      "args": ["--ordner", "C:\\Users\\NAME\\Documents\\Plaene"]
    }
  }
}
```

Danach Claude Desktop neu starten.

## Stand

- Live: fertig (Editor lädt neu, wenn der MCP den Plan ändert)
- Bildschirmfoto: fertig (`blatt_bild`)

## Sicherheit

Die Prüfung ist nur eine Hilfe. Anlagen und Schaltschränke muss immer
eine Elektrofachkraft prüfen.
