# JojoTechLab CAD

Schaltpläne und Platinen in einem Programm. Offline, ohne Konto, in Rust geschrieben.

| Modul | Wofür |
|---|---|
| **Haus** | Hausinstallation, einfache Schaltpläne, Bastelprojekte |
| **Schaltschrank** | Stromlaufpläne, Klemmen, Kabel, Stückliste, Schrank-Aufbau |
| **Platine** | Footprints, Leiterbahnen, Prüfung, Fertigungsdaten |

> **Beta (1.0.0-beta.1):** Das ist eine Testversion. Es kann noch Fehler geben.
> Sichere wichtige Pläne und prüfe jeden Export.

> **Sicherheit:** JojoTechLab CAD ist ein Hilfsmittel. Pläne für Anlagen und
> Schaltschränke muss immer eine Elektrofachkraft prüfen.
> Eine leere Fehlerliste heißt nicht „sicher“.

![Modul Schaltschrank: Hauptstromkreis eines Motors](docs/bilder/schrank.png)

## Das kann Version 1 (Beta)

### Zeichnen (alle Module)

- Symbole setzen, Leitungen ziehen, Einrasten an Anschlüssen
- Mehrere Blätter mit Rahmen und Schriftfeld (A4 quer als Standard)
- Blätter kopieren, mit der Maus sortieren und löschen, Querverweise passen sich an
- Bauteile drehen und spiegeln, die Leitungen bleiben richtig verbunden
- Wert am Bauteil, z. B. „1k“ oder „B16“: steht im Plan unter dem Kennzeichen, zählt in der Stückliste und geht mit nach KiCad
- Querverweise und Kontaktspiegel automatisch, von Hand änderbar
- Symbol-Editor und eigene Symbole für alle Projekte
- Alte Pläne: neue Zeichnungen der Symbole auf Knopfdruck übernehmen, alle Verbindungen bleiben gleich
- KiCad-Symbole importieren (`.kicad_sym`)
- Formblatt frei zeichnen, mit Logo und Variablen
- Symbole aus einer Vorlage, als Kopie oder aus markierten Teilen
- Texte frei setzen, mehrere Teile markieren, kopieren und einfügen (auch in andere Pläne)
- Lineal am Rand zeigt, wo die Potenzialschienen liegen
- Ebenen ausblenden: Hauptstrom, Steuerstrom, Beschriftung, Querverweise
- Suchen und Ersetzen, Pläne vergleichen, mehrere Pläne in Reitern
- Bausteine: fertige Grundschaltungen und eigene Schaltungsteile
- Simulation zum Lernen: Taster drücken, Schütze ziehen an (stark vereinfacht)
- Automatische Sicherung alle zwei Minuten, Projekt-Vorlagen
- Helles oder dunkles Programm, Blattfarben wählbar
- Bauteil-Datenbank mit Import von Hersteller-Katalogen (BMEcat, CSV, ZIP)
- Fotos und Datenblätter an Bauteilen
- Export als PDF, PNG und DXF, auf Wunsch mit englischen Texten
- Listen als CSV für Excel und LibreOffice

### Haus

- Symbole für Grundriss, Stromlaufplan und Basteln, z. B. FI, LS-Schalter (1- bis 4-polig), Klingel, Bewegungsmelder und Rauchmelder
- Grundriss und Stromlaufplan verknüpft: gleiches Kennzeichen = gleiches Gerät
  - Querverweise auf beiden Blättern, umbenennen geht in beide Pläne mit
  - Liste: Was fehlt noch? Alles Fehlende auf Knopfdruck einsetzen
- Räume mit Fläche in m²
- Stromkreise und Verteilerplan
- Sicherungsplan und Prüfprotokoll mit Messwerten als PDF
- Hinweise zu RCD, Leitungsquerschnitt und Ausstattung (Orientierung: DIN 18015-2)

![Modul Haus: Installationsplan mit zwei Räumen](docs/bilder/haus.png)

### Schaltschrank

- Betriebsmittelkennzeichen (Orientierung: IEC 81346)
- Symbole für Steuerung und Hauptstrom, z. B. Wechsler, Wahlschalter, Näherungsschalter, Magnetventil und Frequenzumrichter
- Klemmenplan mit Brücken, Kabelplan mit Aderliste, Verdrahtungsliste
- Klemmen und Kabel aus CSV einlesen
- SPS-Symbole mit E/A-Liste
- Motorschutz: Vorschlag für den Einstellwert aus dem Typenschild
- Etiketten für Geräte, Klemmen, Kabel und Leitungen
- Schrank-Aufbau in 2D: Montageplatte, Hutschienen und Kanäle frei verschieben
- Prüfregeln und Gesamtbericht

### Platine

- Schaltplan übernehmen, Bauteile platzieren, Leiterbahnen und Vias ziehen
- Kupferflächen und Texte im Bestückungsdruck
- Prüfung (DRC/ERC): Kurzschluss, Abstände, offene Verbindungen, Luft- und Kriechstrecken
- Export: Gerber und Bohrdatei, Stückliste, Bestückung, KiCad (`.kicad_pcb`), 3D-Modell (STEP)

![Modul Platine: Bauteile mit Luftlinien](docs/bilder/platine.png)

## Installieren

### Fertig herunterladen (Windows und Linux)

1. Die Seite [Releases](https://github.com/Jojotechlab/JojoTechLab-CAD/releases) öffnen.
2. Bei der neuesten Version unter **Assets** die Datei für dein System anklicken:

| System | Datei endet auf |
|---|---|
| Windows 10 und 11 (64 Bit) | `windows-x64.zip` |
| Linux (64 Bit, ab Ubuntu 22.04 oder Debian 12) | `linux-x64.tar.gz` |

3. Die Datei entpacken. Unter Windows: Rechtsklick → „Alle extrahieren“.
4. `JojoTechLab-CAD.exe` starten (Linux: `./JojoTechLab-CAD`).

> **Windows warnt beim ersten Start?** Das Programm ist nicht signiert.
> Klicke auf „Weitere Informationen“ und dann auf „Trotzdem ausführen“.

Für den Mac gibt es noch keine fertige Datei.

### Selbst bauen (auch macOS)

1. [Rust](https://rustup.rs) installieren (Version 1.89 oder neuer).
   Unter Windows gehören die „C++ Build Tools“ von Visual Studio dazu,
   der Rust-Installer bietet sie an.
2. Quellcode holen und bauen:

```
git clone https://github.com/Jojotechlab/JojoTechLab-CAD.git
cd JojoTechLab-CAD
cargo build --release
```

3. Programm starten:

| System | Datei |
|---|---|
| Windows | `target\release\elektrocad-app.exe` |
| Linux, macOS | `target/release/elektrocad-app` |

Startet es unter Linux nicht, fehlt oft ein Paket.
Bei Ubuntu und Debian hilft: `sudo apt install libxkbcommon-x11-0`

## Erste Schritte

1. Beim ersten Start Module und Erfahrung wählen. Das geht später auch unter „⚙ Einstellungen“.
2. Es öffnet sich ein Beispielprojekt. Mit **Datei → Neu** beginnst du ein eigenes.
3. Oben ein Symbol anklicken und auf das Blatt setzen. Mit **Esc** zurück zur Auswahl.
4. Einen Anschluss anklicken (roter Kreis), dann den nächsten: Die Leitung ist fertig.
5. Mit **Strg+S** speichern, mit **Datei → Als PDF exportieren …** weitergeben.

| Stufe | Zeigt |
|---|---|
| Einsteiger | das Wichtigste: Symbole, Leitungen, Räume, Platine, PDF |
| Fortgeschritten | dazu Stromkreise, Grundriss und Stromlaufplan verknüpfen, Bauteile, Kataloge, Stückliste, Symbol-Editor, Bausteine, Simulation, Betriebsmittel, Leitungen, Klemmenleisten |
| Profi | alles, auch Klemmenplan, Kabel, Querverweise, Schrank-Aufbau, SPS E/A-Liste, Etiketten, Pläne vergleichen, Prüfen & Berichte, KiCad-Import |

Eine Stufe blendet nur Werkzeuge aus. Plan und Warnungen bleiben immer sichtbar.

## Tasten

| Taste | Wirkung |
|---|---|
| Mausrad | Zoom |
| Mittlere oder rechte Maustaste ziehen | Blatt verschieben |
| Bild auf / Bild ab | Blatt wechseln |
| Esc | abbrechen, zurück zur Auswahl |
| Rahmen ziehen, Umschalt+Klick | mehrere Teile markieren |
| Strg+C / Strg+X / Strg+V | kopieren / ausschneiden / einfügen |
| Strg+A | alles auf dem Blatt markieren |
| Strg+F | suchen und ersetzen |
| G | feines Raster an/aus |
| F1 | Liste der Tasten |
| R | drehen |
| H / V | spiegeln (links/rechts, oben/unten) |
| Pfeiltasten | markiertes Bauteil schieben |
| Entf | löschen |
| Strg+Z / Strg+Y | rückgängig / wiederholen |
| Strg+N / Strg+O / Strg+S | neu / öffnen / speichern |
| Platine: F | Seite wechseln (oben/unten) |
| Platine: L | Lage wechseln |
| Platine: V | beim Leiterbahn-Ziehen: Via setzen, auf der anderen Lage weiter |
| Symbol-Editor: F1 | Liste aller Tasten |

## Dateien

- Ein Projekt ist **eine JSON-Datei**. Sie ist lesbar und lässt sich gut mit Git verwalten.
- Deine Pläne bleiben auf deinem Rechner. Das Programm braucht kein Internet.

## Kommandozeile und Claude

`ecad` liest, prüft und exportiert Pläne ohne Fenster:

```
ecad pruefen plan.json                      # Fehler und Warnungen
ecad pdf     plan.json plan.pdf             # alle Blätter als PDF
ecad csv     plan.json stueckliste teile.csv
ecad --help                                 # alle Befehle
```

`ecad-mcp` ist ein MCP-Server. Damit können Claude Desktop und Claude Code
Pläne lesen, prüfen und ändern. Das ist freiwillig und im Programm abschaltbar.
Lässt du Claude einen Plan lesen, geht dessen Inhalt an Claude.
Einrichten: [crates/ecad-mcp/README.md](crates/ecad-mcp/README.md)

Beide Programme liegen im fertigen Paket neben JojoTechLab CAD, nach dem Bauen in `target/release`.

## Was noch fehlt

- Drucken direkt aus dem Programm (bitte über das PDF drucken)
- Import von KiCad-Schaltplänen und -Platinen
- Eigene Footprints zeichnen
- Schrank-Aufbau in 3D, Leitungslängen, Not-Halt-Kette prüfen
- Betrachter für das Handy
- Kupferflächen: Prüfung auf abgetrennte Inseln (bitte im Gerber-Betrachter ansehen)

Vor dem Bestellen einer Platine die Gerber-Dateien immer in einem Gerber-Betrachter prüfen.

## Für Entwickler

Jede Schicht nutzt nur Schichten darunter.

```
1 Oberflächen   elektrocad-app (Fenster, egui)   ecad-cli (Kommandozeile)   ecad-mcp (MCP-Server)
2 Fach-Module   modul-haus   modul-schrank   modul-platine
3 Editor-Basis  ecad-editor
4 Dienste       ecad-format (JSON)   ecad-lib (Symbole, SQLite)   ecad-io (KiCad-Symbole, PDF, Bilder, Kataloge)
5 Kern          ecad-core (Datenmodell, ohne GUI)
```

Koordinaten sind ganze Zahlen in Nanometern (`ecad_core::Laenge`).
So gibt es keine Rundungsfehler, auch bei sehr großen Plänen.

```
cargo run -p elektrocad-app            # Programm starten
cargo run -p ecad-cli -- --help        # Kommandozeile
cargo test --workspace                 # alle Tests
```

- Einstellungen, Bauteil-Datenbank und Vorlagen: Windows `%APPDATA%\JojoTechLab CAD`,
  Linux `~/.config/jojotechlab-cad`, macOS `~/Library/Application Support/JojoTechLab CAD`
  (anderer Pfad für `einstellungen.json`: Umgebungsvariable `ELEKTROCAD_EINSTELLUNGEN`)
- Früher hieß das Programm ElektroCAD. Einige interne Namen sind geblieben, zum Beispiel
  das Crate `elektrocad-app` und die Kennung in den Dateien. So lassen sich alte Pläne
  weiter öffnen. Auch ein alter Daten-Ordner „ElektroCAD“ wird weiter benutzt.
- Welche Stufe was zeigt: `crates/elektrocad-app/src/stufen.rs`
- Fertige Pakete: Ordner `paket`, gebaut von GitHub Actions („Pakete“).
  Neue Version: Nummer in `Cargo.toml` erhöhen. Nach dem Merge in `main` liegt
  unter „Releases“ ein Entwurf bereit, den du nur noch veröffentlichst.

## Lizenz

JojoTechLab CAD ist Open Source unter der **GNU GPL, Version 3** (`GPL-3.0-only`).
Der volle Text steht in [LICENSE](LICENSE).

- Du darfst das Programm kostenlos nutzen, ändern und weitergeben.
- Gibst du es weiter, auch geändert, muss der Quellcode unter derselben Lizenz dabei sein.
- Es gibt keine Garantie und keine Haftung.

Deine eigenen Pläne gehören dir. Die Lizenz gilt nur für das Programm.

Copyright (C) 2026 Jojotechlab
