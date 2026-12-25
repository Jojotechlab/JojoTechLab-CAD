//! Hersteller-Kataloge: viele tausend Artikel auf einmal eintragen.
//!
//! Regeln beim Import (Artikel = Hersteller + Artikelnummer):
//! - neu            → anlegen
//! - schon im Katalog → Daten aktualisieren, von Hand gewähltes Symbol bleibt
//! - eigenes Bauteil  → nie verändern
//!
//! Ein Import ist eine Transaktion: Abbruch oder Fehler lassen alles wie vorher.

use rusqlite::{OptionalExtension, Transaction, params};

use super::{Datenbank, DbFehler, Eintrag, merkmale_text, suche};

/// Ein importierter Katalog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KatalogEintrag {
    pub id: i64,
    pub name: String,
    /// z. B. "BMEcat 2005"
    pub format: String,
    /// Dateiname, aus dem importiert wurde
    pub quelle: String,
    /// Datum des Imports (JJJJ-MM-TT)
    pub importiert: String,
    /// Anzahl Artikel
    pub artikel: usize,
}

/// Zähler nach einem Import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportErgebnis {
    pub neu: usize,
    pub aktualisiert: usize,
    /// Gibt es schon als eigenes Bauteil: nicht verändert
    pub eigene: usize,
}

/// Laufender Import. Erst [`KatalogImport::fertig`] speichert,
/// ohne `fertig` wird alles zurückgenommen.
pub struct KatalogImport<'a> {
    transaktion: Transaction<'a>,
    katalog: i64,
    ergebnis: ImportErgebnis,
}

impl KatalogImport<'_> {
    /// Einen Artikel eintragen. Hersteller, Artikelnummer und Bezeichnung müssen
    /// gefüllt sein, ein Symbol muss es in der Datenbank geben.
    pub fn artikel(&mut self, e: &Eintrag) -> Result<(), DbFehler> {
        if e.bezeichnung.trim().is_empty() {
            return Err(DbFehler::BezeichnungLeer);
        }
        if e.hersteller.trim().is_empty() || e.artikelnummer.trim().is_empty() {
            return Err(DbFehler::ArtikelUnvollstaendig(e.bezeichnung.clone()));
        }
        // Gibt es den Artikel schon? (Katalog, von Hand geändert)
        let vorhanden: Option<(i64, Option<i64>, bool)> = self
            .transaktion
            .prepare_cached(
                "SELECT id, katalog, von_hand FROM bauteile
                 WHERE hersteller = ?1 AND artikelnummer = ?2 AND artikelnummer <> ''",
            )?
            .query_row(params![e.hersteller, e.artikelnummer], |z| {
                Ok((z.get(0)?, z.get(1)?, z.get(2)?))
            })
            .optional()?;
        match vorhanden {
            None => {
                self.transaktion
                    .prepare_cached(
                        "INSERT INTO bauteile (bezeichnung, hersteller, artikelnummer,
                         datenblatt, beschreibung, ean, klasse, merkmale, katalog,
                         kennbuchstabe, symbol, footprint, suchtext)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    )?
                    .execute(params![
                        e.bezeichnung,
                        e.hersteller,
                        e.artikelnummer,
                        e.datenblatt,
                        e.beschreibung,
                        e.ean,
                        e.klasse,
                        merkmale_text(&e.merkmale),
                        self.katalog,
                        e.kennbuchstabe,
                        e.symbol,
                        e.footprint,
                        suche::suchtext(e),
                    ])?;
                self.ergebnis.neu += 1;
            }
            Some((_, None, _)) => self.ergebnis.eigene += 1,
            Some((id, Some(_), von_hand)) => {
                let mut e = e.clone();
                if von_hand {
                    (e.kennbuchstabe, e.symbol, e.footprint) = self
                        .transaktion
                        .prepare_cached(
                            "SELECT kennbuchstabe, symbol, footprint FROM bauteile WHERE id = ?1",
                        )?
                        .query_row([id], |z| Ok((z.get(0)?, z.get(1)?, z.get(2)?)))?;
                }
                self.transaktion
                    .prepare_cached(
                        "UPDATE bauteile SET bezeichnung = ?1, datenblatt = ?2,
                         beschreibung = ?3, ean = ?4, klasse = ?5, merkmale = ?6, katalog = ?7,
                         kennbuchstabe = ?8, symbol = ?9, footprint = ?10, suchtext = ?11
                         WHERE id = ?12",
                    )?
                    .execute(params![
                        e.bezeichnung,
                        e.datenblatt,
                        e.beschreibung,
                        e.ean,
                        e.klasse,
                        merkmale_text(&e.merkmale),
                        self.katalog,
                        e.kennbuchstabe,
                        e.symbol,
                        e.footprint,
                        suche::suchtext(&e),
                        id,
                    ])?;
                self.ergebnis.aktualisiert += 1;
            }
        }
        Ok(())
    }

    /// Alles speichern.
    pub fn fertig(self) -> Result<ImportErgebnis, DbFehler> {
        self.transaktion.commit()?;
        Ok(self.ergebnis)
    }
}

impl Datenbank {
    /// Import beginnen. Gleicher Katalog-Name = der Katalog wird aktualisiert.
    pub fn katalog_beginnen(
        &self,
        name: &str,
        format: &str,
        quelle: &str,
    ) -> Result<KatalogImport<'_>, DbFehler> {
        let transaktion = self.verbindung.unchecked_transaction()?;
        let katalog = transaktion.query_row(
            "INSERT INTO kataloge (name, format, quelle, importiert)
             VALUES (?1, ?2, ?3, date('now', 'localtime'))
             ON CONFLICT(name) DO UPDATE SET format = excluded.format,
             quelle = excluded.quelle, importiert = excluded.importiert
             RETURNING id",
            params![name, format, quelle],
            |z| z.get(0),
        )?;
        Ok(KatalogImport {
            transaktion,
            katalog,
            ergebnis: ImportErgebnis::default(),
        })
    }

    /// Alle importierten Kataloge, sortiert nach Name.
    pub fn kataloge(&self) -> Result<Vec<KatalogEintrag>, DbFehler> {
        let mut abfrage = self.verbindung.prepare(
            "SELECT id, name, format, quelle, importiert,
             (SELECT COUNT(*) FROM bauteile WHERE katalog = kataloge.id)
             FROM kataloge ORDER BY name COLLATE NOCASE",
        )?;
        let liste = abfrage.query_map([], |z| {
            Ok(KatalogEintrag {
                id: z.get(0)?,
                name: z.get(1)?,
                format: z.get(2)?,
                quelle: z.get(3)?,
                importiert: z.get(4)?,
                artikel: z.get::<_, i64>(5)? as usize,
            })
        })?;
        Ok(liste.collect::<Result<_, _>>()?)
    }

    /// Katalog mit allen seinen Artikeln löschen. Pläne behalten ihre Angaben.
    /// Gibt die Anzahl gelöschter Artikel zurück.
    pub fn katalog_loeschen(&self, id: i64) -> Result<usize, DbFehler> {
        let t = self.verbindung.unchecked_transaction()?;
        let n = t.execute("DELETE FROM bauteile WHERE katalog = ?1", [id])?;
        t.execute("DELETE FROM kataloge WHERE id = ?1", [id])?;
        t.commit()?;
        Ok(n)
    }

    /// Nur Bauteile mit Footprint (Platine), ohne den ganzen Katalog zu laden.
    pub fn mit_footprint(&self) -> Result<Vec<Eintrag>, DbFehler> {
        let sql = format!(
            "SELECT {} FROM bauteile WHERE footprint <> '' ORDER BY bezeichnung, id",
            super::SPALTEN
        );
        let mut abfrage = self.verbindung.prepare_cached(&sql)?;
        let liste = abfrage.query_map([], super::eintrag_aus_zeile)?;
        Ok(liste.collect::<Result<_, _>>()?)
    }
}
