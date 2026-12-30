//! Stückliste für das ganze Projekt (alle Module) und CSV-Ausgabe.
//!
//! Regeln:
//! - Ein Gerät = ein Kennzeichen. Spule und Kontakte von "-K1" zählen als 1 Stück.
//! - Geräte mit gleichem Artikel (Hersteller + Artikelnummer + Bezeichnung)
//!   werden zu einer Position zusammengefasst.
//! - Geräte ohne Artikel werden nach Symbol zusammengefasst ("Artikel fehlt").
//!   Steht ein Gerät auch im Grundriss, zählt das Symbol von dort.
//! - Der Wert ("1k") trennt Positionen: Widerstände mit 1k und 10k sind zwei. Nur
//!   mit Artikelnummer zählt er nicht, dann ist das Teil schon eindeutig.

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
    /// Wert, z. B. "1k" ("" = keiner oder Artikelnummer vorhanden)
    pub wert: String,
    /// Kennzeichen, sortiert, z. B. ["-K1", "-K2"]
    pub kennzeichen: Vec<String>,
    /// Blattnummern ab 1, sortiert
    pub blaetter: Vec<usize>,
}

impl Position {
    /// Text für die Spalte "Bezeichnung", mit Wert: "widerstand 1k (Artikel fehlt)".
    pub fn bezeichnung(&self) -> String {
        let name = match &self.artikel {
            Some(a) => &a.bezeichnung,
            None => &self.symbol,
        };
        let mut t = name.clone();
        // Steht der Wert schon in der Bezeichnung, dann nicht doppelt
        let drin = name.split_whitespace().any(|w| w == self.wert);
        if !self.wert.is_empty() && !drin {
            t = format!("{t} {}", self.wert);
        }
        if self.artikel.is_none() {
            t.push_str(" (Artikel fehlt)");
        }
        t
    }
}

/// Ein Gerät mit allen seinen Teilen.
struct Geraet<'a> {
    artikel: Option<&'a Artikel>,
    symbol: &'a str,
    wert: &'a str,
    blaetter: Vec<usize>,
}

/// Stückliste des ganzen Projekts berechnen.
pub fn stueckliste(projekt: &Projekt) -> Vec<Position> {
    // 1. Geräte sammeln, nach Kennzeichen
    let mut geraete: BTreeMap<&str, Geraet> = BTreeMap::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        // Unterbrechungspunkte sind kein Gerät
        for teil in blatt
            .bauteile
            .iter()
            .filter(|t| !projekt.ist_unterbrechung(t))
        {
            let g = geraete
                .entry(teil.kennzeichen.as_str())
                .or_insert_with(|| Geraet {
                    artikel: None,
                    symbol: teil.symbol.as_str(),
                    wert: "",
                    blaetter: Vec::new(),
                });
            if projekt.ist_einpolig(teil) {
                g.symbol = teil.symbol.as_str();
            }
            // Erster Artikel gewinnt (z. B. an der Spule eingetragen), Wert genauso
            if g.artikel.is_none() {
                g.artikel = teil.artikel.as_ref();
            }
            if g.wert.is_empty() {
                g.wert = teil.wert().unwrap_or("");
            }
            if !g.blaetter.contains(&(i + 1)) {
                g.blaetter.push(i + 1);
            }
        }
    }

    // 2. Nach Artikel bzw. Symbol und nach Wert zusammenfassen
    type Schluessel<'a> = (u8, &'a str, &'a str, &'a str, (String, u64, String));
    let mut gruppen: BTreeMap<Schluessel, Position> = BTreeMap::new();
    for (bmk, mut g) in geraete {
        if g.artikel
            .is_some_and(|a| !a.artikelnummer.trim().is_empty())
        {
            g.wert = "";
        }
        let wert = natuerlich(g.wert); // 1k vor 10k
        let schluessel = match g.artikel {
            Some(a) => (0, &*a.hersteller, &*a.artikelnummer, &*a.bezeichnung, wert),
            // Ohne Artikel ans Ende
            None => (1, g.symbol, "", "", wert),
        };
        let p = gruppen.entry(schluessel).or_insert_with(|| Position {
            pos: 0,
            menge: 0,
            artikel: g.artikel.cloned(),
            symbol: g.symbol.to_string(),
            wert: g.wert.to_string(),
            kennzeichen: Vec::new(),
            blaetter: Vec::new(),
        });
        p.menge += 1;
        p.kennzeichen.push(bmk.to_string());
        for b in g.blaetter {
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
pub fn natuerlich(s: &str) -> (String, u64, String) {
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
    fn wert_trennt_positionen() {
        let mut p = projekt();
        let b = p.blatt_anlegen("Drei");
        let mut ids = Vec::new();
        for (i, wert) in ["1k", "10k", "1k", ""].iter().enumerate() {
            let lage = Lage::bei(Punkt::mm(0, 0));
            let bmk = format!("-R{}", i + 1);
            let id = p.bauteil_setzen(b, "teil", bmk, lage).unwrap();
            p.daten_setzen(id, crate::WERT, wert).unwrap();
            ids.push(id);
        }
        let text = |p: &Projekt| -> Vec<String> {
            let liste = stueckliste(p);
            let r = liste.iter().filter(|x| x.kennzeichen[0].starts_with("-R"));
            r.map(|x| format!("{} {}", x.kennzeichen.join(","), x.bezeichnung()))
                .collect()
        };
        let soll = [
            "-R1,-R3 teil 1k (Artikel fehlt)",
            "-R2 teil 10k (Artikel fehlt)",
        ];
        assert_eq!(text(&p), soll);
        // Artikel ohne Nummer: Der Wert trennt weiter, steht aber nicht doppelt da
        for (id, name) in ids
            .iter()
            .zip(["Widerstand", "Widerstand 10k", "Widerstand"])
        {
            let a = Artikel {
                bezeichnung: name.into(),
                ..Artikel::default()
            };
            p.artikel_setzen(*id, Some(a)).unwrap();
        }
        assert_eq!(text(&p), ["-R1,-R3 Widerstand 1k", "-R2 Widerstand 10k"]);
        // Mit Artikelnummer zählt nur noch der Artikel
        for id in &ids[..3] {
            p.artikel_setzen(*id, Some(artikel("R-1"))).unwrap();
        }
        assert_eq!(text(&p), ["-R1,-R2,-R3 Schütz 24 V"]);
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
