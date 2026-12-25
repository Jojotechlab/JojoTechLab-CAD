//! Beispiel-Bauteile für die Platine: Symbol + Footprint + Pin-Pad-Zuordnung.
//!
//! Hersteller und Artikelnummern sind ausgedacht (keine echten Daten).

use ecad_core::SymbolDef;
use ecad_lib::{Datenbank, DbFehler, Eintrag};

use crate::footprints::grundfootprints;

/// Grund-Footprints in die Datenbank schreiben (vorhandene werden aktualisiert).
pub fn footprints_fuellen(db: &Datenbank) -> Result<usize, DbFehler> {
    let liste = grundfootprints();
    for fp in &liste {
        db.footprint_speichern(fp)?;
    }
    Ok(liste.len())
}

/// Footprints, die Symbole (z. B. Bastel-Symbole) und Beispiel-Bauteile eintragen.
/// Bauteile nur, wenn es noch keins mit Footprint gibt.
pub fn beispiel_fuellen(db: &Datenbank, symbole: &[SymbolDef]) -> Result<(), DbFehler> {
    footprints_fuellen(db)?;
    for s in symbole {
        db.symbol_speichern(s)?;
    }
    if !db.mit_footprint()?.is_empty() {
        return Ok(());
    }
    let teil =
        |bez: &str, art: &str, kb: &str, sym: &str, fp: &str, pins: &[(&str, &str)]| Eintrag {
            bezeichnung: bez.into(),
            hersteller: "Beispiel GmbH".into(),
            artikelnummer: art.into(),
            kennbuchstabe: kb.into(),
            symbol: sym.into(),
            footprint: fp.into(),
            pinbelegung: pins
                .iter()
                .map(|(pin, pad)| (pin.to_string(), pad.to_string()))
                .collect(),
            ..Eintrag::default()
        };
    let led = [("K", "1"), ("A", "2")];
    for e in [
        teil(
            "Widerstand 1 kΩ, 0207",
            "BSP-R-1K",
            "R",
            "widerstand",
            "R-axial-RM10.16",
            &[],
        ),
        teil(
            "Widerstand 10 kΩ, SMD 0805",
            "BSP-R-10K-0805",
            "R",
            "widerstand",
            "SMD-0805",
            &[],
        ),
        teil("LED rot 5 mm", "BSP-LED-R5", "P", "led", "LED-5mm", &led),
        teil("LED grün 3 mm", "BSP-LED-G3", "P", "led", "LED-3mm", &led),
        teil(
            "Diode 1 A, 1000 V",
            "BSP-D-1A",
            "R",
            "diode",
            "Diode-DO41",
            &led,
        ),
        teil(
            "Kondensator 100 nF",
            "BSP-C-100N",
            "C",
            "kondensator",
            "C-Scheibe-RM5.08",
            &[],
        ),
        teil(
            "Elko 100 µF, 25 V",
            "BSP-ELKO-100U",
            "C",
            "elko",
            "Elko-D5-RM2.0",
            &[("+", "1"), ("-", "2")],
        ),
        // Pinfolge E-B-C ist nur ein Beispiel: immer Datenblatt prüfen!
        teil(
            "Transistor NPN, TO-92 (E-B-C)",
            "BSP-T-NPN",
            "Q",
            "transistor_npn",
            "TO-92",
            &[("E", "1"), ("B", "2"), ("C", "3")],
        ),
    ] {
        // Fehlt ein Symbol (z. B. nicht übergeben), Bauteil ohne Symbol anlegen
        let mut e = e;
        if db.symbol(&e.symbol)?.is_none() {
            e.symbol.clear();
            e.pinbelegung.clear();
        }
        db.bauteil_speichern(&e)?;
    }
    Ok(())
}
