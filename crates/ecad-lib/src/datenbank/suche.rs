//! Schnelle Suche, auch bei 100.000 Katalog-Artikeln.
//!
//! Jede Zeile hat eine Spalte `suchtext` in vereinfachter Schreibweise
//! ([`suchform`]). Der Suchbegriff wird genauso vereinfacht, dann reicht SQL:
//! - "SCHÜTZ", "Schuetz" und "schütz" sind gleich
//! - "24V" und "24 V" sind gleich
//! - "2,5" und "2.5" sind gleich
//! - Artikelnummern gehen mit und ohne Striche

use rusqlite::{Connection, params, params_from_iter, types::Value};

use super::{Datenbank, DbFehler, Eintrag, SPALTEN, eintrag_aus_zeile};

/// Einheiten, die ohne Leerzeichen an die Zahl gehängt werden.
const EINHEITEN: [&str; 16] = [
    "v", "a", "w", "ma", "ka", "mv", "kv", "kw", "va", "kva", "hz", "mm", "mm²", "m", "ohm", "nm",
];

/// Was gesucht wird.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Suche {
    /// Jedes Wort muss irgendwo vorkommen ("" = alles)
    pub text: String,
    /// Nur dieser Hersteller ("" = alle)
    pub hersteller: String,
    /// Nur Teile mit Symbol (lassen sich direkt setzen)
    pub nur_mit_symbol: bool,
    /// Höchstens so viele Treffer zurückgeben (0 = alle)
    pub grenze: usize,
}

/// Ergebnis: die ersten Treffer und wie viele es insgesamt sind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Treffer {
    pub liste: Vec<Eintrag>,
    pub gesamt: usize,
}

/// Text für die Suche vereinfachen, z. B. "Schütz 2,5 mm²" → "schuetz 2.5mm²".
pub fn suchform(text: &str) -> String {
    let mut glatt = String::with_capacity(text.len() + 8);
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => glatt.push_str("ae"),
            'ö' => glatt.push_str("oe"),
            'ü' => glatt.push_str("ue"),
            'ß' => glatt.push_str("ss"),
            ',' => glatt.push('.'),
            c => glatt.push(c),
        }
    }
    let mut aus = String::with_capacity(glatt.len());
    for wort in glatt.split_whitespace() {
        // "24 v" → "24v"
        let einheit = EINHEITEN.contains(&wort.trim_end_matches(['.', ';', ')']));
        if !aus.is_empty() && !(einheit && aus.ends_with(|c: char| c.is_ascii_digit())) {
            aus.push(' ');
        }
        aus.push_str(wort);
    }
    aus
}

/// Inhalt der Spalte `suchtext`. Vorne steht die Artikelnummer ohne Striche:
/// so erkennt die Sortierung Treffer am Anfang der Nummer.
pub(super) fn suchtext(e: &Eintrag) -> String {
    let nummer: String = suchform(&e.artikelnummer)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let mut t = format!(
        "{nummer} {}",
        suchform(&format!(
            "{} {} {} {} {} {} {} {} {}",
            e.artikelnummer,
            e.bezeichnung,
            e.hersteller,
            e.kennbuchstabe,
            e.symbol,
            e.footprint,
            e.ean,
            e.klasse,
            e.beschreibung,
        ))
    );
    for m in &e.merkmale {
        t.push(' ');
        t.push_str(&suchform(&format!("{} {}", m.name, m.wert_text())));
    }
    t
}

/// Datei aus einer älteren Version: Suchtext für alle Zeilen berechnen.
pub(super) fn suchtexte_nachtragen(db: &Connection) -> Result<(), DbFehler> {
    let sql = format!("SELECT {SPALTEN} FROM bauteile WHERE suchtext = ''");
    let offen: Vec<Eintrag> = db
        .prepare(&sql)?
        .query_map([], eintrag_aus_zeile)?
        .collect::<Result<_, _>>()?;
    for e in &offen {
        db.execute(
            "UPDATE bauteile SET suchtext = ?1 WHERE id = ?2",
            params![suchtext(e), e.id],
        )?;
    }
    Ok(())
}

impl Datenbank {
    /// Suche: jedes Wort muss irgendwo vorkommen (Groß/klein egal).
    /// Beispiel: "schütz 24" findet "Schütz 3-polig, Spule 24 V DC".
    pub fn suchen(&self, text: &str) -> Result<Vec<Eintrag>, DbFehler> {
        let suche = Suche {
            text: text.into(),
            ..Suche::default()
        };
        Ok(self.suchen_mit(&suche)?.liste)
    }

    /// Suche mit Filtern. Reihenfolge: Artikelnummer beginnt mit dem Suchwort,
    /// dann eigene Bauteile, dann Katalog-Artikel (jeweils nach Bezeichnung).
    pub fn suchen_mit(&self, suche: &Suche) -> Result<Treffer, DbFehler> {
        let form = suchform(&suche.text);
        let woerter: Vec<&str> = form
            .split_whitespace()
            .map(|w| w.trim_matches(['.', ';']))
            .filter(|w| !w.is_empty())
            .collect();
        let mut bedingung = vec!["1".to_string()];
        let mut werte: Vec<Value> = Vec::new();
        for w in &woerter {
            werte.push(Value::Text(w.to_string()));
            bedingung.push(format!("instr(suchtext, ?{}) > 0", werte.len()));
        }
        if !suche.hersteller.is_empty() {
            werte.push(Value::Text(suche.hersteller.clone()));
            bedingung.push(format!("hersteller = ?{}", werte.len()));
        }
        if suche.nur_mit_symbol {
            bedingung.push("symbol <> ''".into());
        }
        let bedingung = bedingung.join(" AND ");
        let nummer_zuerst = if woerter.is_empty() {
            ""
        } else {
            "instr(suchtext, ?1) <> 1, "
        };
        let grenze = match suche.grenze {
            0 => String::new(),
            n => format!(" LIMIT {n}"),
        };
        // Erst nur die Ids sortieren: die langen Texte braucht nur die fertige Liste
        let sql = format!(
            "SELECT {SPALTEN} FROM bauteile WHERE id IN (
                 SELECT id FROM bauteile WHERE {bedingung}
                 ORDER BY {nummer_zuerst}katalog IS NOT NULL, bezeichnung, id{grenze})
             ORDER BY {nummer_zuerst}katalog IS NOT NULL, bezeichnung, id"
        );
        let liste: Vec<Eintrag> = self
            .verbindung
            .prepare_cached(&sql)?
            .query_map(params_from_iter(&werte), eintrag_aus_zeile)?
            .collect::<Result<_, _>>()?;
        let gesamt = if suche.grenze == 0 || liste.len() < suche.grenze {
            liste.len()
        } else {
            let n: i64 = self
                .verbindung
                .prepare_cached(&format!("SELECT COUNT(*) FROM bauteile WHERE {bedingung}"))?
                .query_row(params_from_iter(&werte), |z| z.get(0))?;
            n as usize
        };
        Ok(Treffer { liste, gesamt })
    }

    /// Alle Hersteller, sortiert (für die Auswahl-Liste).
    pub fn hersteller(&self) -> Result<Vec<String>, DbFehler> {
        let mut abfrage = self.verbindung.prepare(
            "SELECT DISTINCT hersteller FROM bauteile WHERE hersteller <> ''
             ORDER BY hersteller COLLATE NOCASE",
        )?;
        let namen = abfrage.query_map([], |z| z.get(0))?;
        Ok(namen.collect::<Result<_, _>>()?)
    }
}
