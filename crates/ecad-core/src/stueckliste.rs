//! Stückliste für das ganze Projekt (alle Module) und CSV-Ausgabe.
//!
//! Regeln:
//! - Ein Gerät = ein Kennzeichen. Spule und Kontakte von "-K1" zählen als 1 Stück.
//! - Geräte mit gleichem Artikel (Hersteller + Artikelnummer + Bezeichnung)
//!   werden zu einer Position zusammengefasst.
//! - Geräte ohne Artikel werden nach Symbol zusammengefasst ("Artikel fehlt").
//!   Steht ein Gerät auch im Grundriss, zählt das Symbol von dort.

use std::collections::BTreeMap;

use crate::{Artikel, Projekt};

/// Eine Position der Stückliste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    /// Laufende Nummer ab 1
    pub pos: usize,
    pub menge: usize,
    /// Artikel aus der Datenbank, `None` = noch keiner gewählt
    pub artikel: Option<Artikel>,
    /// Symbolname (für Positionen ohne Artikel)
    pub symbol: String,
    /// Kennzeichen, sortiert, z. B. ["-K1", "-K2"]
    pub kennzeichen: Vec<String>,
    /// Blattnummern ab 1, sortiert
    pub blaetter: Vec<usize>,
}

impl Position {
    /// Text für die Spalte "Bezeichnung".
    pub fn bezeichnung(&self) -> String {
        match &self.artikel {
            Some(a) => a.bezeichnung.clone(),
            None => format!("{} (Artikel fehlt)", self.symbol),
        }
    }
}

/// Stückliste des ganzen Projekts berechnen.
pub fn stueckliste(projekt: &Projekt) -> Vec<Position> {
    // 1. Geräte sammeln: Kennzeichen → (Artikel, Symbol, Blätter)
    let mut geraete: BTreeMap<&str, (Option<&Artikel>, &str, Vec<usize>)> = BTreeMap::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        // Unterbrechungspunkte sind kein Gerät
        for teil in blatt
            .bauteile
            .iter()
            .filter(|t| !projekt.ist_unterbrechung(t))
        {
            let g = geraete.entry(teil.kennzeichen.as_str()).or_insert((
                None,
                teil.symbol.as_str(),
                Vec::new(),
            ));
            if projekt.ist_einpolig(teil) {
                g.1 = teil.symbol.as_str();
            }
            // Erster Artikel gewinnt (z. B. an der Spule eingetragen)
            if g.0.is_none() {
                g.0 = teil.artikel.as_ref();
            }
            if !g.2.contains(&(i + 1)) {
                g.2.push(i + 1);
            }
        }
    }

    // 2. Nach Artikel bzw. Symbol zusammenfassen
    type Schluessel = (u8, String, String, String);
    let mut gruppen: BTreeMap<Schluessel, Position> = BTreeMap::new();
    for (bmk, (artikel, symbol, blaetter)) in geraete {
        let schluessel = match artikel {
            Some(a) => (
                0,
                a.hersteller.clone(),
                a.artikelnummer.clone(),
                a.bezeichnung.clone(),
            ),
            // Ohne Artikel ans Ende
            None => (1, symbol.to_string(), String::new(), String::new()),
        };
        let p = gruppen.entry(schluessel).or_insert_with(|| Position {
            pos: 0,
            menge: 0,
            artikel: artikel.cloned(),
            symbol: symbol.to_string(),
            kennzeichen: Vec::new(),
            blaetter: Vec::new(),
        });
        p.menge += 1;
        p.kennzeichen.push(bmk.to_string());
        for b in blaetter {
            if !p.blaetter.contains(&b) {
                p.blaetter.push(b);
            }
        }
    }
    let mut liste: Vec<Position> = gruppen.into_values().collect();
    for (i, p) in liste.iter_mut().enumerate() {
        p.pos = i + 1;
        p.kennzeichen.sort_by_cached_key(|k| natuerlich(k));
        p.blaetter.sort_unstable();
    }
    liste
}

/// Sortierschlüssel: "-K2" vor "-K10".
pub(crate) fn natuerlich(s: &str) -> (String, u64, String) {
    let start = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let ende = s[start..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(s.len(), |e| start + e);
    let zahl = s[start..ende].parse().unwrap_or(0);
    (s[..start].to_string(), zahl, s[ende..].to_string())
}

/// Stückliste als Text-Tabelle.
pub fn als_text(liste: &[Position]) -> String {
    if liste.is_empty() {
        return "Keine Bauteile im Projekt.\n".into();
    }
    let mut t = String::from(
        "Pos  Menge  Bezeichnung                      Hersteller      Artikelnr.      Kennzeichen\n",
    );
    for p in liste {
        let (h, n) = p
            .artikel
            .as_ref()
            .map(|a| (a.hersteller.as_str(), a.artikelnummer.as_str()))
            .unwrap_or(("-", "-"));
        t.push_str(&format!(
            "{:<4} {:>5}  {:<32} {:<15} {:<15} {}\n",
            p.pos,
            p.menge,
            p.bezeichnung(),
            h,
            n,
            p.kennzeichen.join(", ")
        ));
    }
    t
}

/// Ein CSV-Feld: mit Anführungszeichen, wenn nötig.
fn feld(text: &str) -> String {
    if text.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// Tabelle als CSV für Excel/LibreOffice (deutsch):
/// Trennzeichen ";", Zeilenende CRLF, UTF-8 mit BOM (damit Umlaute stimmen).
pub fn csv(kopf: &[&str], zeilen: &[Vec<String>]) -> String {
    let mut t = String::from('\u{feff}');
    let zeile = |werte: Vec<String>| werte.join(";") + "\r\n";
    t.push_str(&zeile(kopf.iter().map(|k| feld(k)).collect()));
    for z in zeilen {
        t.push_str(&zeile(z.iter().map(|w| feld(w)).collect()));
    }
    t
}

/// Stückliste als CSV.
pub fn als_csv(liste: &[Position]) -> String {
    let zeilen: Vec<Vec<String>> = liste
        .iter()
        .map(|p| {
            let a = p.artikel.clone().unwrap_or_default();
            let blaetter: Vec<String> = p.blaetter.iter().map(|b| b.to_string()).collect();
            vec![
                p.pos.to_string(),
                p.menge.to_string(),
                p.bezeichnung(),
                a.hersteller,
                a.artikelnummer,
                p.kennzeichen.join(", "),
                blaetter.join(", "),
            ]
        })
        .collect();
    csv(
        &[
            "Pos",
            "Menge",
            "Bezeichnung",
            "Hersteller",
            "Artikelnummer",
            "Kennzeichen",
            "Blatt",
        ],
        &zeilen,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lage, Punkt, SymbolArt, SymbolDef};

    fn artikel(nr: &str) -> Artikel {
        Artikel {
            bezeichnung: "Schütz 24 V".into(),
            hersteller: "Beispiel GmbH".into(),
            artikelnummer: nr.into(),
            ..Artikel::default()
        }
    }

    fn projekt() -> Projekt {
        let mut p = Projekt::neu("Test");
        p.symbol_hinzufuegen(SymbolDef {
            name: "teil".into(),
            kennbuchstabe: "K".into(),
            art: SymbolArt::Allgemein,
            pins: Vec::new(),
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        })
        .unwrap();
        let b1 = p.blatt_anlegen("Eins");
        let b2 = p.blatt_anlegen("Zwei");
        let mut setzen = |b, bmk: &str, art: Option<Artikel>| {
            let id = p
                .bauteil_setzen(b, "teil", bmk, Lage::bei(Punkt::mm(0, 0)))
                .unwrap();
            let t = p
                .blaetter
                .iter_mut()
                .flat_map(|x| &mut x.bauteile)
                .find(|t| t.id == id);
            t.unwrap().artikel = art;
        };
        // -K1: Spule (mit Artikel) auf Blatt 1, Kontakt auf Blatt 2 = 1 Gerät
        setzen(b1, "-K1", Some(artikel("S-24")));
        setzen(b2, "-K1", None);
        setzen(b1, "-K10", Some(artikel("S-24")));
        setzen(b1, "-K2", Some(artikel("S-24")));
        setzen(b2, "-F1", None);
        p
    }

    #[test]
    fn geraete_zaehlen_einmal_und_gleiche_artikel_zusammen() {
        let liste = stueckliste(&projekt());
        assert_eq!(liste.len(), 2);
        assert_eq!(liste[0].menge, 3);
        assert_eq!(liste[0].kennzeichen, ["-K1", "-K2", "-K10"]);
        assert_eq!(liste[0].blaetter, [1, 2]);
        assert_eq!(liste[1].bezeichnung(), "teil (Artikel fehlt)");
        assert_eq!(liste[1].pos, 2);
    }

    #[test]
    fn csv_fuer_excel() {
        let text = als_csv(&stueckliste(&projekt()));
        assert!(text.starts_with('\u{feff}'));
        let zeilen: Vec<&str> = text.trim_start_matches('\u{feff}').split("\r\n").collect();
        assert_eq!(
            zeilen[0],
            "Pos;Menge;Bezeichnung;Hersteller;Artikelnummer;Kennzeichen;Blatt"
        );
        assert_eq!(
            zeilen[1],
            "1;3;Schütz 24 V;Beispiel GmbH;S-24;-K1, -K2, -K10;1, 2"
        );
        assert_eq!(feld("a;b"), "\"a;b\"");
        assert_eq!(feld("x;\"y\""), "\"x;\"\"y\"\"\"");
    }
}
