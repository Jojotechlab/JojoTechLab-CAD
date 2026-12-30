//! Bauteil-Datenbank in einer SQLite-Datei (z. B. `bauteile.db`).
//!
//! Vier Tabellen:
//! - `symbole`:    Name → Symbol als JSON (gleicher Aufbau wie im Plan)
//! - `footprints`: Name → Footprint als JSON (Platine)
//! - `bauteile`:   echte Teile mit Hersteller, Artikelnummer, Symbol, Footprint
//!   und Pin-Pad-Zuordnung
//! - `kataloge`:   importierte Hersteller-Kataloge (siehe `katalog.rs`)
//!
//! Dazu `merker`: einmalige Arbeiten, die schon erledigt sind (siehe `eigene.rs`).
//!
//! Gesucht wird in der Spalte `suchtext` (siehe `suche.rs`).

use std::collections::BTreeMap;
use std::path::Path;

use ecad_core::{Merkmal, SymbolDef};
use rusqlite::{Connection, OptionalExtension, params};

mod eigene;
mod fehler;
mod footprints;
mod katalog;
mod suche;

pub use fehler::DbFehler;
pub use katalog::{ImportErgebnis, KatalogEintrag, KatalogImport};
pub use suche::{Suche, Treffer, suchform};

/// Version des Datenbank-Aufbaus. Bei Änderungen hochzählen.
/// 2 = Footprints + Pin-Pad-Zuordnung (Phase 4 Platine)
/// 3 = Hersteller-Kataloge + Suchtext
pub const DB_VERSION: i64 = 3;

const AUFBAU: &str = "
CREATE TABLE IF NOT EXISTS symbole (
    name  TEXT PRIMARY KEY,
    daten TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS footprints (
    name  TEXT PRIMARY KEY,
    daten TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS kataloge (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    format     TEXT NOT NULL DEFAULT '',
    quelle     TEXT NOT NULL DEFAULT '',
    importiert TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS bauteile (
    id            INTEGER PRIMARY KEY,
    bezeichnung   TEXT NOT NULL,
    hersteller    TEXT NOT NULL DEFAULT '',
    artikelnummer TEXT NOT NULL DEFAULT '',
    kennbuchstabe TEXT NOT NULL DEFAULT '',
    symbol        TEXT NOT NULL DEFAULT '',
    footprint     TEXT NOT NULL DEFAULT '',
    datenblatt    TEXT NOT NULL DEFAULT '',
    beschreibung  TEXT NOT NULL DEFAULT ''
);
CREATE UNIQUE INDEX IF NOT EXISTS artikel
    ON bauteile (hersteller, artikelnummer) WHERE artikelnummer <> '';
";

/// Spalten, die es in älteren Dateien noch nicht gibt (Name, Typ).
const NEUE_SPALTEN: [(&str, &str); 7] = [
    ("pinbelegung", "TEXT NOT NULL DEFAULT ''"), // Version 2
    ("ean", "TEXT NOT NULL DEFAULT ''"),         // ab hier Version 3
    ("klasse", "TEXT NOT NULL DEFAULT ''"),
    ("merkmale", "TEXT NOT NULL DEFAULT ''"),
    // NULL = eigenes Bauteil
    ("katalog", "INTEGER"),
    // 1 = Symbol/Kennbuchstabe/Footprint von Hand gesetzt, neuer Import lässt es stehen
    ("von_hand", "INTEGER NOT NULL DEFAULT 0"),
    ("suchtext", "TEXT NOT NULL DEFAULT ''"),
];

/// Ein Bauteil in der Datenbank.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Eintrag {
    /// `None` = noch nicht gespeichert.
    pub id: Option<i64>,
    /// z. B. "Schütz 3-polig, 24 V DC"
    pub bezeichnung: String,
    pub hersteller: String,
    pub artikelnummer: String,
    /// Kennbuchstabe, z. B. "K" für Schütz/Relais
    pub kennbuchstabe: String,
    /// Name des Symbols in der Datenbank ("" = keins)
    pub symbol: String,
    /// Name des Footprints für die Platine ("" = keiner)
    pub footprint: String,
    /// Pin-Pad-Zuordnung, nur Abweichungen (Pin → Pad).
    /// Fehlt ein Pin, gilt Pad = Pin-Nummer.
    pub pinbelegung: BTreeMap<String, String>,
    /// Link oder Pfad zum Datenblatt
    pub datenblatt: String,
    pub beschreibung: String,
    /// EAN/GTIN (Strichcode-Nummer)
    pub ean: String,
    /// Klasse aus dem Katalog, z. B. "EC000066" (ETIM)
    pub klasse: String,
    /// Technische Daten
    pub merkmale: Vec<Merkmal>,
    /// Aus welchem Katalog (`None` = eigenes Bauteil)
    pub katalog: Option<i64>,
}

/// Offene Bauteil-Datenbank.
pub struct Datenbank {
    verbindung: Connection,
}

const SPALTEN: &str = "id, bezeichnung, hersteller, artikelnummer, kennbuchstabe, \
                       symbol, footprint, datenblatt, beschreibung, pinbelegung, \
                       ean, klasse, merkmale, katalog";

fn eintrag_aus_zeile(z: &rusqlite::Row<'_>) -> rusqlite::Result<Eintrag> {
    Ok(Eintrag {
        id: Some(z.get(0)?),
        bezeichnung: z.get(1)?,
        hersteller: z.get(2)?,
        artikelnummer: z.get(3)?,
        kennbuchstabe: z.get(4)?,
        symbol: z.get(5)?,
        footprint: z.get(6)?,
        datenblatt: z.get(7)?,
        beschreibung: z.get(8)?,
        pinbelegung: belegung_lesen(&z.get::<_, String>(9)?),
        ean: z.get(10)?,
        klasse: z.get(11)?,
        merkmale: serde_json::from_str(&z.get::<_, String>(12)?).unwrap_or_default(),
        katalog: z.get(13)?,
    })
}

/// Pin-Pad-Zuordnung aus der Spalte lesen ("" = keine Abweichung).
fn belegung_lesen(text: &str) -> BTreeMap<String, String> {
    serde_json::from_str(text).unwrap_or_default()
}

/// Pin-Pad-Zuordnung für die Spalte ("" wenn leer).
fn belegung_text(b: &BTreeMap<String, String>) -> String {
    if b.is_empty() {
        String::new()
    } else {
        serde_json::to_string(b).unwrap_or_default()
    }
}

/// Technische Daten für die Spalte ("" wenn leer).
fn merkmale_text(m: &[Merkmal]) -> String {
    if m.is_empty() {
        String::new()
    } else {
        serde_json::to_string(m).unwrap_or_default()
    }
}

impl Datenbank {
    /// Datei öffnen oder neu anlegen.
    pub fn oeffnen(pfad: impl AsRef<Path>) -> Result<Datenbank, DbFehler> {
        Datenbank::einrichten(Connection::open(pfad)?)
    }

    /// Nur im Arbeitsspeicher (für Tests).
    pub fn im_speicher() -> Result<Datenbank, DbFehler> {
        Datenbank::einrichten(Connection::open_in_memory()?)
    }

    fn einrichten(verbindung: Connection) -> Result<Datenbank, DbFehler> {
        let version: i64 = verbindung.query_row("PRAGMA user_version", [], |z| z.get(0))?;
        if version > DB_VERSION {
            return Err(DbFehler::ZuNeu(version));
        }
        // Alles oder nichts: bricht der Umbau ab, bleibt die alte Datei wie sie war
        let umbau = verbindung.unchecked_transaction()?;
        umbau.execute_batch(AUFBAU)?;
        for (name, typ) in NEUE_SPALTEN {
            if umbau
                .prepare(&format!("SELECT {name} FROM bauteile LIMIT 0"))
                .is_err()
            {
                umbau.execute_batch(&format!("ALTER TABLE bauteile ADD COLUMN {name} {typ}"))?;
            }
        }
        umbau.execute_batch("CREATE INDEX IF NOT EXISTS bauteile_katalog ON bauteile (katalog)")?;
        suche::suchtexte_nachtragen(&umbau)?;
        umbau.pragma_update(None, "user_version", DB_VERSION)?;
        umbau.commit()?;
        Ok(Datenbank { verbindung })
    }

    // ---------- Symbole ----------

    /// Symbol speichern (gleicher Name = überschreiben).
    pub fn symbol_speichern(&self, symbol: &SymbolDef) -> Result<(), DbFehler> {
        let daten = serde_json::to_string(symbol)?;
        self.verbindung.execute(
            "INSERT INTO symbole (name, daten) VALUES (?1, ?2)
             ON CONFLICT(name) DO UPDATE SET daten = excluded.daten",
            params![symbol.name, daten],
        )?;
        Ok(())
    }

    /// Symbol nach Name laden.
    pub fn symbol(&self, name: &str) -> Result<Option<SymbolDef>, DbFehler> {
        let daten: Option<String> = self
            .verbindung
            .query_row("SELECT daten FROM symbole WHERE name = ?1", [name], |z| {
                z.get(0)
            })
            .optional()?;
        Ok(match daten {
            Some(d) => Some(serde_json::from_str(&d)?),
            None => None,
        })
    }

    /// Symbol löschen. `false`, wenn es den Namen nicht gab.
    /// Geht nicht, solange ein Bauteil das Symbol benutzt.
    pub fn symbol_loeschen(&self, name: &str) -> Result<bool, DbFehler> {
        let benutzt: i64 = self.verbindung.query_row(
            "SELECT COUNT(*) FROM bauteile WHERE symbol = ?1",
            [name],
            |z| z.get(0),
        )?;
        if benutzt > 0 {
            return Err(DbFehler::SymbolBenutzt(name.into(), benutzt as usize));
        }
        Ok(self
            .verbindung
            .execute("DELETE FROM symbole WHERE name = ?1", [name])?
            > 0)
    }

    /// Alle Symbolnamen, sortiert.
    pub fn symbolnamen(&self) -> Result<Vec<String>, DbFehler> {
        let mut abfrage = self
            .verbindung
            .prepare("SELECT name FROM symbole ORDER BY name")?;
        let namen = abfrage.query_map([], |z| z.get(0))?;
        Ok(namen.collect::<Result<_, _>>()?)
    }

    // ---------- Bauteile ----------

    /// Bauteil neu anlegen (`id` = None) oder ändern. Gibt die Id zurück.
    pub fn bauteil_speichern(&self, e: &Eintrag) -> Result<i64, DbFehler> {
        if e.bezeichnung.trim().is_empty() {
            return Err(DbFehler::BezeichnungLeer);
        }
        if !e.symbol.is_empty() && self.symbol(&e.symbol)?.is_none() {
            return Err(DbFehler::SymbolFehlt(e.symbol.clone()));
        }
        self.footprint_pruefen(e)?;
        let belegung = belegung_text(&e.pinbelegung);
        let merkmale = merkmale_text(&e.merkmale);
        let suchtext = suche::suchtext(e);
        let ergebnis = match e.id {
            None => self
                .verbindung
                .execute(
                    "INSERT INTO bauteile (bezeichnung, hersteller, artikelnummer, kennbuchstabe,
                     symbol, footprint, datenblatt, beschreibung, pinbelegung,
                     ean, klasse, merkmale, suchtext)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    params![
                        e.bezeichnung,
                        e.hersteller,
                        e.artikelnummer,
                        e.kennbuchstabe,
                        e.symbol,
                        e.footprint,
                        e.datenblatt,
                        e.beschreibung,
                        belegung,
                        e.ean,
                        e.klasse,
                        merkmale,
                        suchtext,
                    ],
                )
                .map(|_| self.verbindung.last_insert_rowid()),
            Some(id) => self
                .verbindung
                .execute(
                    // Rechts vom "=" stehen immer die alten Werte
                    "UPDATE bauteile SET von_hand = von_hand OR kennbuchstabe <> ?4
                     OR symbol <> ?5 OR footprint <> ?6 OR pinbelegung <> ?9,
                     bezeichnung = ?1, hersteller = ?2,
                     artikelnummer = ?3, kennbuchstabe = ?4, symbol = ?5,
                     footprint = ?6, datenblatt = ?7, beschreibung = ?8,
                     pinbelegung = ?9, ean = ?10, klasse = ?11, merkmale = ?12,
                     suchtext = ?13 WHERE id = ?14",
                    params![
                        e.bezeichnung,
                        e.hersteller,
                        e.artikelnummer,
                        e.kennbuchstabe,
                        e.symbol,
                        e.footprint,
                        e.datenblatt,
                        e.beschreibung,
                        belegung,
                        e.ean,
                        e.klasse,
                        merkmale,
                        suchtext,
                        id,
                    ],
                )
                .map(|_| id),
        };
        ergebnis.map_err(|fehler| match fehler {
            // UNIQUE-Index "artikel" verletzt
            rusqlite::Error::SqliteFailure(f, _)
                if f.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                DbFehler::ArtikelDoppelt(format!("{} {}", e.hersteller, e.artikelnummer))
            }
            andere => DbFehler::Sqlite(andere),
        })
    }

    /// Bauteil nach Id.
    pub fn bauteil(&self, id: i64) -> Result<Option<Eintrag>, DbFehler> {
        let sql = format!("SELECT {SPALTEN} FROM bauteile WHERE id = ?1");
        Ok(self
            .verbindung
            .query_row(&sql, [id], eintrag_aus_zeile)
            .optional()?)
    }

    /// Bauteil löschen. `false`, wenn es die Id nicht gab.
    pub fn bauteil_loeschen(&self, id: i64) -> Result<bool, DbFehler> {
        Ok(self
            .verbindung
            .execute("DELETE FROM bauteile WHERE id = ?1", [id])?
            > 0)
    }

    /// Alle Bauteile, sortiert nach Bezeichnung. Mit Katalogen können das sehr
    /// viele sein: für Listen besser `suchen_mit` nehmen.
    pub fn alle(&self) -> Result<Vec<Eintrag>, DbFehler> {
        let sql = format!("SELECT {SPALTEN} FROM bauteile ORDER BY bezeichnung, id");
        let mut abfrage = self.verbindung.prepare(&sql)?;
        let liste = abfrage.query_map([], eintrag_aus_zeile)?;
        Ok(liste.collect::<Result<_, _>>()?)
    }

    /// Anzahl (Symbole, Bauteile). Footprints: `footprintnamen().len()`.
    pub fn anzahl(&self) -> Result<(usize, usize), DbFehler> {
        let zaehle = |tabelle: &str| -> Result<usize, DbFehler> {
            let n: i64 =
                self.verbindung
                    .query_row(&format!("SELECT COUNT(*) FROM {tabelle}"), [], |z| z.get(0))?;
            Ok(n as usize)
        };
        Ok((zaehle("symbole")?, zaehle("bauteile")?))
    }

    /// Grundsymbole und ausgedachte Beispiel-Bauteile eintragen.
    /// Vorhandene Symbole werden aktualisiert, Bauteile nur bei leerer Tabelle angelegt.
    pub fn beispiel_fuellen(&self) -> Result<(), DbFehler> {
        for s in crate::grundsymbole() {
            self.symbol_speichern(&s)?;
        }
        if self.anzahl()?.1 > 0 {
            return Ok(());
        }
        // Ausgedachte Daten! Keine echten Herstellerangaben.
        let teil = |bez: &str, art: &str, kb: &str, sym: &str| Eintrag {
            bezeichnung: bez.into(),
            hersteller: "Beispiel GmbH".into(),
            artikelnummer: art.into(),
            kennbuchstabe: kb.into(),
            symbol: sym.into(),
            ..Eintrag::default()
        };
        for e in [
            teil("Schütz 3-polig, Spule 24 V DC", "BSP-SCH-24", "K", "spule"),
            teil("Hilfsschalter 1 Schließer", "BSP-HS-10", "K", "schliesser"),
            teil("Hilfsschalter 1 Öffner", "BSP-HS-01", "K", "oeffner"),
            teil("Drucktaster grün, 1 Schließer", "BSP-DT-G", "S", "taster"),
            teil("Leuchtmelder grün, 24 V", "BSP-LM-G24", "P", "meldeleuchte"),
            teil(
                "Leitungsschutzschalter B16, 1-polig",
                "BSP-LS-B16",
                "F",
                "sicherung",
            ),
            teil("Durchgangsklemme 2,5 mm²", "BSP-KL-25", "X", "klemme"),
            teil("Drehstrommotor 0,75 kW", "BSP-M-075", "M", "motor"),
            teil("Lampe E27", "BSP-LA-E27", "E", "lampe"),
        ] {
            self.bauteil_speichern(&e)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod katalog_tests;
#[cfg(test)]
mod tests;
