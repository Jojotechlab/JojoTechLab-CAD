//! Footprints in der Datenbank und Prüfung der Pin-Pad-Zuordnung.

use ecad_core::{Footprint, pinbelegung};
use rusqlite::{OptionalExtension, params};

use super::{Datenbank, DbFehler, Eintrag};

impl Datenbank {
    /// Footprint speichern (gleicher Name = überschreiben).
    pub fn footprint_speichern(&self, fp: &Footprint) -> Result<(), DbFehler> {
        let daten = serde_json::to_string(fp)?;
        self.verbindung.execute(
            "INSERT INTO footprints (name, daten) VALUES (?1, ?2)
             ON CONFLICT(name) DO UPDATE SET daten = excluded.daten",
            params![fp.name, daten],
        )?;
        Ok(())
    }

    /// Footprint nach Name laden.
    pub fn footprint(&self, name: &str) -> Result<Option<Footprint>, DbFehler> {
        let daten: Option<String> = self
            .verbindung
            .query_row(
                "SELECT daten FROM footprints WHERE name = ?1",
                [name],
                |z| z.get(0),
            )
            .optional()?;
        Ok(match daten {
            Some(d) => Some(serde_json::from_str(&d)?),
            None => None,
        })
    }

    /// Alle Footprint-Namen, sortiert.
    pub fn footprintnamen(&self) -> Result<Vec<String>, DbFehler> {
        let mut abfrage = self
            .verbindung
            .prepare("SELECT name FROM footprints ORDER BY name")?;
        let namen = abfrage.query_map([], |z| z.get(0))?;
        Ok(namen.collect::<Result<_, _>>()?)
    }

    /// Footprint vorhanden? Passt die Pin-Pad-Zuordnung zum Symbol?
    pub(super) fn footprint_pruefen(&self, e: &Eintrag) -> Result<(), DbFehler> {
        if e.footprint.is_empty() {
            if !e.pinbelegung.is_empty() {
                return Err(DbFehler::BelegungFalsch("kein Footprint gewählt".into()));
            }
            return Ok(());
        }
        let Some(fp) = self.footprint(&e.footprint)? else {
            return Err(DbFehler::FootprintFehlt(e.footprint.clone()));
        };
        // Ohne Symbol gibt es nichts zuzuordnen
        let Some(symbol) = self.symbol(&e.symbol)? else {
            return Ok(());
        };
        let p = pinbelegung::pruefen(&symbol, &fp, &e.pinbelegung);
        if p.ist_ok() {
            Ok(())
        } else {
            Err(DbFehler::BelegungFalsch(p.meldungen().join("; ")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Laenge, Pad, PadArt, PadForm, Punkt};

    /// Kleiner Footprint mit zwei Pads "1" und "2".
    fn zweipol() -> Footprint {
        let pad = |nr: &str, x: i64| Pad {
            nummer: nr.into(),
            position: Punkt::mm(x, 0),
            groesse: Punkt::mm(2, 2),
            form: PadForm::Rund,
            art: PadArt::Tht {
                bohrung: Laenge::mm_f(0.8),
            },
        };
        Footprint {
            name: "Test-2".into(),
            pads: vec![pad("1", -2), pad("2", 2)],
            courtyard: (Punkt::mm(-4, -2), Punkt::mm(4, 2)),
            ..Footprint::default()
        }
    }

    fn db() -> Datenbank {
        let db = Datenbank::im_speicher().unwrap();
        db.beispiel_fuellen().unwrap();
        db.footprint_speichern(&zweipol()).unwrap();
        db
    }

    #[test]
    fn footprint_hin_und_zurueck() {
        let db = db();
        assert_eq!(db.footprint("Test-2").unwrap(), Some(zweipol()));
        assert_eq!(db.footprintnamen().unwrap(), vec!["Test-2"]);
        assert!(db.footprint("fehlt").unwrap().is_none());
    }

    #[test]
    fn bauteil_mit_footprint_und_belegung() {
        let db = db();
        // Symbol "lampe" hat Pins "X1" und "X2"
        let mut e = Eintrag {
            bezeichnung: "Lampe auf Platine".into(),
            symbol: "lampe".into(),
            footprint: "Test-2".into(),
            ..Eintrag::default()
        };
        e.pinbelegung.insert("X1".into(), "2".into());
        e.pinbelegung.insert("X2".into(), "1".into());
        let id = db.bauteil_speichern(&e).unwrap();
        let zurueck = db.bauteil(id).unwrap().unwrap();
        assert_eq!(zurueck.pinbelegung, e.pinbelegung);
        assert_eq!(db.suchen("test-2").unwrap().len(), 1);
    }

    #[test]
    fn falsche_zuordnung_wird_abgelehnt() {
        let db = db();
        let mut e = Eintrag {
            bezeichnung: "Falsch".into(),
            symbol: "lampe".into(),
            footprint: "gibtsnicht".into(),
            ..Eintrag::default()
        };
        assert!(matches!(
            db.bauteil_speichern(&e),
            Err(DbFehler::FootprintFehlt(_))
        ));
        e.footprint = "Test-2".into();
        e.pinbelegung.insert("X1".into(), "2".into()); // beide auf Pad 2
        e.pinbelegung.insert("X2".into(), "2".into());
        assert!(matches!(
            db.bauteil_speichern(&e),
            Err(DbFehler::BelegungFalsch(_))
        ));
    }

    #[test]
    fn alte_datenbank_wird_erweitert() {
        let pfad = std::env::temp_dir().join(format!("ecad-db-v1-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&pfad);
        {
            // Aufbau wie in Version 1, ohne Footprints und Pin-Belegung
            let alt = rusqlite::Connection::open(&pfad).unwrap();
            alt.execute_batch(
                "CREATE TABLE symbole (name TEXT PRIMARY KEY, daten TEXT NOT NULL);
                 CREATE TABLE bauteile (id INTEGER PRIMARY KEY, bezeichnung TEXT NOT NULL,
                   hersteller TEXT NOT NULL DEFAULT '', artikelnummer TEXT NOT NULL DEFAULT '',
                   kennbuchstabe TEXT NOT NULL DEFAULT '', symbol TEXT NOT NULL DEFAULT '',
                   footprint TEXT NOT NULL DEFAULT '', datenblatt TEXT NOT NULL DEFAULT '',
                   beschreibung TEXT NOT NULL DEFAULT '');
                 INSERT INTO bauteile (bezeichnung) VALUES ('Altes Teil');
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        }
        let db = Datenbank::oeffnen(&pfad).unwrap();
        let alle = db.alle().unwrap();
        assert_eq!(alle[0].bezeichnung, "Altes Teil");
        assert!(alle[0].pinbelegung.is_empty());
        db.footprint_speichern(&zweipol()).unwrap();
        drop(db);
        let _ = std::fs::remove_file(&pfad);
    }
}
