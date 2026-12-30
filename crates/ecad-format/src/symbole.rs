//! Symbol-Bibliothek als eigene Datei: Symbole speichern und in andere Projekte laden.
//!
//! Aufbau (JSON, wie die Projektdatei):
//! ```json
//! { "format": "elektrocad-symbole", "version": 1, "symbole": [ ... ] }
//! ```
//! Herkunft und Lizenz importierter Symbole (z. B. KiCad) bleiben in der Datei erhalten.

use std::path::Path;

use ecad_core::{Projekt, SymbolDef};
use serde::{Deserialize, Serialize};

use crate::LadeFehler;

/// Kennung am Dateianfang.
pub const KENNUNG: &str = "elektrocad-symbole";

/// Version des Bibliotheks-Formats.
pub const VERSION: u32 = 1;

/// Übliche Dateiendung (Inhalt ist JSON).
pub const DATEIENDUNG: &str = "json";

#[derive(Serialize)]
struct BibAus<'a> {
    format: &'a str,
    version: u32,
    symbole: Vec<&'a SymbolDef>,
}

#[derive(Deserialize)]
struct BibEin {
    format: String,
    version: u32,
    symbole: Vec<SymbolDef>,
}

/// Symbole als JSON-Text, nach Namen sortiert (saubere Git-Diffs).
pub fn als_text<'a>(symbole: impl IntoIterator<Item = &'a SymbolDef>) -> String {
    let mut liste: Vec<&SymbolDef> = symbole.into_iter().collect();
    liste.sort_by(|a, b| a.name.cmp(&b.name));
    let mut text = serde_json::to_string_pretty(&BibAus {
        format: KENNUNG,
        version: VERSION,
        symbole: liste,
    })
    .expect("Symbole sind immer als JSON darstellbar");
    text.push('\n');
    text
}

/// Symbole aus JSON-Text lesen.
pub fn aus_text(text: &str) -> Result<Vec<SymbolDef>, LadeFehler> {
    #[derive(Deserialize)]
    struct Kopf {
        format: String,
        version: u32,
    }
    let kopf: Kopf = serde_json::from_str(text)?;
    if kopf.format != KENNUNG {
        return Err(LadeFehler::FalschesFormat(kopf.format));
    }
    if kopf.version > VERSION {
        return Err(LadeFehler::ZuNeu(kopf.version));
    }
    let mut bib: BibEin = serde_json::from_str(text)?;
    debug_assert_eq!((bib.format.as_str(), bib.version), (KENNUNG, kopf.version));
    bib.symbole
        .iter_mut()
        .for_each(SymbolDef::einpolig_nachtragen);
    Ok(bib.symbole)
}

/// Symbole in eine Datei speichern.
pub fn speichern<'a>(
    symbole: impl IntoIterator<Item = &'a SymbolDef>,
    pfad: impl AsRef<Path>,
) -> Result<(), LadeFehler> {
    crate::sicher_schreiben(pfad, als_text(symbole))?;
    Ok(())
}

/// Symbole aus einer Datei laden.
pub fn laden(pfad: impl AsRef<Path>) -> Result<Vec<SymbolDef>, LadeFehler> {
    aus_text(&std::fs::read_to_string(pfad)?)
}

/// Ergebnis beim Übernehmen ins Projekt.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Uebernahme {
    /// Neu hinzugefügt
    pub neu: Vec<String>,
    /// Vorhanden und ersetzt
    pub ersetzt: Vec<String>,
    /// Vorhanden und gleich geblieben (nicht ersetzt)
    pub uebersprungen: Vec<String>,
    /// Abgelehnt, weil der Plan sonst widersprüchlich wäre (Grund als Text)
    pub abgelehnt: Vec<String>,
}

impl Uebernahme {
    /// Kurze Meldung für die Oberfläche.
    pub fn meldung(&self) -> String {
        let mut text = format!(
            "{} neu, {} ersetzt, {} übersprungen (Name schon da)",
            self.neu.len(),
            self.ersetzt.len(),
            self.uebersprungen.len()
        );
        if !self.abgelehnt.is_empty() {
            text.push_str(&format!(
                ", {} abgelehnt: {}",
                self.abgelehnt.len(),
                self.abgelehnt.join("; ")
            ));
        }
        text
    }
}

/// Symbole ins Projekt übernehmen. `ersetzen = true`: gleichnamige Symbole werden überschrieben,
/// Leitungen gehen mit. Sonst bleiben sie, wie sie sind.
pub fn uebernehmen(projekt: &mut Projekt, symbole: Vec<SymbolDef>, ersetzen: bool) -> Uebernahme {
    let mut u = Uebernahme::default();
    for s in symbole {
        let name = s.name.clone();
        match projekt.symbole.get(&name) {
            None => match projekt.symbol_hinzufuegen(s) {
                Ok(()) => u.neu.push(name),
                Err(e) => u.abgelehnt.push(e.to_string()),
            },
            Some(alt) if ersetzen && *alt != s => match projekt.symbol_erneuern(s) {
                Ok(_) => u.ersetzt.push(name),
                Err(e) => u.abgelehnt.push(e.to_string()),
            },
            Some(_) => u.uebersprungen.push(name),
        }
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::{Form, PinDef, Punkt, Quelle, SymbolArt};

    fn sym(name: &str) -> SymbolDef {
        SymbolDef {
            name: name.into(),
            kennbuchstabe: "K".into(),
            art: SymbolArt::Spule,
            pins: vec![PinDef {
                nummer: "A1".into(),
                position: Punkt::mm(0, -5),
                ..Default::default()
            }],
            grafik: vec![Form::rechteck_mm((-2.5, -2.5), (2.5, 2.5))],
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        }
    }

    #[test]
    fn speichern_und_laden_gleich() {
        let mut b = sym("b_spule");
        b.quelle = Some(Quelle {
            herkunft: "KiCad: Test".into(),
            lizenz: "CC-BY-SA-4.0".into(),
        });
        let a = sym("a_spule");
        let text = als_text([&b, &a]);
        assert!(text.starts_with("{\n  \"format\": \"elektrocad-symbole\""));
        let zurueck = aus_text(&text).unwrap();
        // Sortiert nach Namen, Lizenz bleibt erhalten
        assert_eq!(zurueck, vec![a, b]);
    }

    #[test]
    fn falsche_dateien() {
        assert!(matches!(
            aus_text(r#"{"format":"elektrocad","version":1,"projekt":{}}"#),
            Err(LadeFehler::FalschesFormat(_))
        ));
        assert!(matches!(
            aus_text(r#"{"format":"elektrocad-symbole","version":99,"symbole":[]}"#),
            Err(LadeFehler::ZuNeu(99))
        ));
        assert!(matches!(aus_text("kein json"), Err(LadeFehler::Json(_))));
    }

    #[test]
    fn uebernehmen_mit_und_ohne_ersetzen() {
        let mut p = Projekt::neu("Test");
        p.symbol_hinzufuegen(sym("da")).unwrap();
        let mut geaendert = sym("da");
        geaendert.kennbuchstabe = "Q".into();
        let u = uebernehmen(&mut p, vec![sym("neu"), geaendert.clone()], false);
        assert_eq!(
            (u.neu.len(), u.ersetzt.len(), u.uebersprungen.len()),
            (1, 0, 1)
        );
        assert_eq!(p.symbole["da"].kennbuchstabe, "K");
        let u = uebernehmen(&mut p, vec![geaendert], true);
        assert_eq!(u.ersetzt, ["da"]);
        assert_eq!(p.symbole["da"].kennbuchstabe, "Q");
        assert_eq!(
            u.meldung(),
            "0 neu, 1 ersetzt, 0 übersprungen (Name schon da)"
        );
    }

    #[test]
    fn unpassendes_symbol_wird_abgelehnt_und_gemeldet() {
        let mut p = Projekt::neu("Test");
        p.symbol_hinzufuegen(sym("spule")).unwrap();
        let mut kontakt = sym("kontakt");
        kontakt.pins[0].nummer = "13".into();
        p.symbol_hinzufuegen(kontakt).unwrap();
        let b = p.blatt_anlegen("1");
        let lage = ecad_core::Lage::default();
        p.bauteil_setzen(b, "spule", "-K1", lage).unwrap();
        p.bauteil_setzen(b, "kontakt", "-K1", lage).unwrap();
        // "kontakt" aus der Datei hat plötzlich Pin A1 wie die Spule
        let u = uebernehmen(&mut p, vec![sym("kontakt")], true);
        assert!(u.ersetzt.is_empty());
        assert!(u.meldung().contains("1 abgelehnt"), "{}", u.meldung());
        assert!(u.meldung().contains("-K1:A1"), "{}", u.meldung());
        // Der Plan bleibt ladbar
        assert_eq!(crate::aus_text(&crate::als_text(&p)).unwrap(), p);
        // Doppelte Pin-Nummer im Symbol selbst
        let mut doppelt = sym("neu");
        doppelt.pins.push(doppelt.pins[0].clone());
        let u = uebernehmen(&mut p, vec![doppelt], false);
        assert_eq!((u.neu.len(), u.abgelehnt.len()), (0, 1));
    }
}
