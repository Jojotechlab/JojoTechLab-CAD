//! Hilfetext von `ecad` (`ecad --help`).

/// Hilfetext.
pub const HILFE: &str = "\
ecad: JojoTechLab CAD auf der Kommandozeile

LESEN UND PRÜFEN
  ecad info      <plan.json>     Übersicht: Blätter, Bauteile, Leitungen
  ecad pruefen   <plan.json>     Fehler und Warnungen (Ende-Code 1 bei Fehler)
  ecad netze     <plan.json>     Netzliste je Blatt
  ecad klemmen   <plan.json>     Klemmen kurz (Netze je Klemme)
  ecad klemmenplan <plan.json>   Klemmenplan: innen/außen, Art (N, PE), Brücken
  ecad kabelplan <plan.json>     Kabel mit Aderliste (Adern automatisch aus dem Plan)
  ecad verdrahtung <plan.json>   Verdrahtungsliste: Nummer, Anschlüsse, mm², Farbe
  ecad kontakte  <plan.json>     Kontaktspiegel aller Spulen
  ecad inhalt    <plan.json>     Inhaltsverzeichnis: Blätter mit Geräten, Leitungen
  ecad bericht   <plan.json> [ziel.md]  Gesamtbericht (Markdown): alle Listen + Prüfung
  ecad aufbau    <plan.json>     Schrank-Aufbau: Platten, Schienen-Belegung, Befunde
  ecad querverweise <plan.json>  Alle Querverweise: automatisch, von Hand, weicht ab
  ecad stromkreise <plan.json>   Verteilerplan (Hausinstallation)
  ecad raeume    <plan.json>     Räume mit Fläche und Steckdosen/Leuchten
  ecad verknuepfung <plan.json>  Haus: Welches Gerät steht im Grundriss und im
                                 Stromlaufplan (gleiches Kennzeichen), was fehlt?
  ecad stueckliste <plan.json>   Stückliste aller Module (Haus, Schaltschrank …)
  ecad betriebsmittel <plan.json> Geräte mit Kennzeichen (BMK) und Aufgabe
  ecad kennbuchstaben            Kennbuchstaben nach IEC 81346-2
  ecad pdf       <plan.json> [ziel.pdf]  Alle Blätter als PDF (mit Rahmen und Schriftfeld)
  ecad gerber    <plan.json> [ordner]   Platine: Gerber, Bohrdatei, Stückliste, Bestückung
  ecad kicad-pcb <plan.json> [ziel]     Platine als KiCad-Datei (.kicad_pcb, z. B. für SolidCraft)
  ecad step      <plan.json> [ziel]     Platine als 3D-Modell (STEP, Quader)
  Mit --json kommt die Ausgabe als JSON.

CSV (für Excel/LibreOffice, Trennzeichen ;)
  ecad csv <plan.json> <liste> [ziel.csv]
      liste = stueckliste | stromkreise | raeume | klemmen | kabel | leitungen
              | querverweise | aufbau | verknuepfung
      Ohne Ziel wird die CSV hier ausgegeben.

ÄNDERN (mit --probe wird nur gezeigt, was sich ändern würde)
  ecad neu        <plan.json>               Beispielplan anlegen
  ecad umbenennen <plan.json> <alt> <neu>   Kennzeichen ändern, z. B. -K1 -K5
  ecad anschluss-nummer <plan.json> <kennzeichen:nr> <neu>
                                            nur an diesem Bauteil, z. B. -K1:13 23
  ecad wert       <plan.json> <kennzeichen> <wert>
                                            Wert am Bauteil, z. B. -R1 1k oder -F1 B16
                                            (leer = entfernen)
  ecad blatt-kopieren <plan.json> <blatt>   Blatt kopieren (Nummer oder Name), Geräte
                                            bekommen dort neue Kennzeichen
  ecad blatt-verschieben <plan.json> <blatt> <nummer>
                                            Blatt an eine andere Stelle, z. B. 5 2
  ecad blatt-loeschen <plan.json> <blatt>   Blatt mit allem löschen
  ecad symbole-erneuern <plan.json> [symbol …]
                                            alte Symbole im Plan durch die aktuellen
                                            ersetzen, Leitungen gehen mit (ohne Namen:
                                            alle mit den gleichen Anschlüssen)
  ecad kicad      <plan.json> <datei>       KiCad-Symbole (.kicad_sym) übernehmen
  ecad formatieren <plan.json>              Datei sauber neu schreiben
  ecad nummerieren <plan.json>              Geräte neu durchzählen (-K1, -K2 …)
                                            in Lese-Reihenfolge: Blatt, Spalte, Zeile
  ecad anlage-ort <plan.json> <blatt> <anlage> <ort>
                                            =Anlage +Ort vor alle Kennzeichen eines
                                            Blatts, z. B. 2 A1 S1 (- = entfernen)
  ecad kabel-neu <plan.json> <kabel> <typ> <von> <nach> [länge]
                                            z. B. -W1 \"ÖLFLEX 4G1,5\" -X5 -M2 \"10 m\"
  ecad klemme-funktion <plan.json> <klemme> <text>
                                            Funktion im Klemmenplan, z. B. -X1:3 \"Motor W\"
                                            (leerer Text = wieder automatisch)
  ecad kabel-loeschen <plan.json> <kabel>   Kabel entfernen
  ecad leitungen-beschriften <plan.json>    Leitungen ohne Nummer/Farbe beschriften
                                            (Nummer = Potenzial oder Blatt.n)
  ecad stromlaufplan-auto <plan.json>       Haus: Was nur im Grundriss steht, auf ein
                                            neues Blatt setzen (noch ohne Leitungen)
  ecad aufbau-auto <plan.json> [breite höhe]
                                            Schrank-Geräte auf die Hutschienen setzen
                                            (ohne Platte: neue, Standard 600 × 800 mm)
  ecad querverweise-zuruecksetzen <plan.json> [alle]
                                            abweichende Hand-Querverweise löschen
                                            (mit alle: auch gleiche und ausgeblendete)

BAUTEIL-DATENBANK
  ecad db-neu    <bauteile.db>            Datenbank mit Beispielen anlegen
  ecad db-suchen <bauteile.db> [Wörter]   Bauteile suchen, z. B. schütz 24
  ecad db-zeigen <bauteile.db> <Id>       ein Bauteil ganz zeigen
  ecad db-kicad  <bauteile.db> <datei>    KiCad-Symbole in die Datenbank holen
  ecad db-katalog <bauteile.db> <datei> [hersteller]
                                          Hersteller-Katalog importieren: BMEcat (.xml),
                                          CSV oder ZIP. Hersteller nur, wenn er in der
                                          Datei fehlt
  ecad db-kataloge <bauteile.db>          importierte Kataloge zeigen
  ecad db-katalog-loeschen <bauteile.db> <Id>
                                          Katalog mit allen Artikeln entfernen

  ecad --version   Version anzeigen
  ecad --help      diese Hilfe

Hinweis: Die Prüfung ist nur eine Hilfe. Pläne für Anlagen und
Schaltschränke muss immer eine Elektrofachkraft prüfen.
";
