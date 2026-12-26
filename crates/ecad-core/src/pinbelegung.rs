//! Pin-Pad-Zuordnung: welcher Symbol-Pin liegt auf welchem Footprint-Pad?
//!
//! Gespeichert werden nur Abweichungen. Fehlt ein Pin in der Liste,
//! gilt: Pad-Nummer = Pin-Nummer (z. B. Pin "1" → Pad "1").
//!
//! ```text
//!  Symbol LED          Footprint LED-5mm
//!   A ──────────────►  Pad 2 (Anode)
//!   K ──────────────►  Pad 1 (Kathode, eckig)
//! ```

use std::collections::BTreeMap;

use crate::footprint::Footprint;
use crate::modell::SymbolDef;

/// Pin-Nummer → Pad-Nummer (nur Abweichungen).
pub type Belegung = BTreeMap<String, String>;

/// Pad für einen Pin: aus der Liste, sonst gleiche Nummer.
pub fn pad_fuer<'a>(pin: &'a str, belegung: &'a Belegung) -> &'a str {
    belegung.get(pin).map(String::as_str).unwrap_or(pin)
}

/// Bekannte Namen: Kathode/Plus auf Pad 1, Anode/Minus auf Pad 2.
const BEKANNT: [(&str, &str); 4] = [("K", "1"), ("A", "2"), ("+", "1"), ("-", "2")];

/// Vorschlag für eine Belegung:
/// 1. gleiche Nummer, 2. bekannte Namen (K, A, +, -), 3. der Reihe nach.
pub fn vorschlag(symbol: &SymbolDef, footprint: &Footprint) -> Belegung {
    let pads = footprint.pad_nummern();
    let mut frei: Vec<&str> = pads
        .iter()
        .copied()
        .filter(|p| !symbol.pins.iter().any(|pin| pin.nummer == *p))
        .collect();
    let mut belegung = Belegung::new();
    let mut offen = Vec::new();
    for pin in &symbol.pins {
        if pads.contains(&pin.nummer.as_str()) {
            continue; // gleiche Nummer: keine Abweichung nötig
        }
        let bekannt = BEKANNT
            .iter()
            .find(|(n, pad)| *n == pin.nummer && frei.contains(pad));
        match bekannt {
            Some((_, pad)) => {
                frei.retain(|p| p != pad);
                belegung.insert(pin.nummer.clone(), pad.to_string());
            }
            None => offen.push(pin.nummer.clone()),
        }
    }
    for (pin, pad) in offen.into_iter().zip(frei) {
        belegung.insert(pin, pad.to_string());
    }
    belegung
}

/// Ergebnis der Prüfung einer Belegung.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pruefung {
    /// Paare Pin → Pad, in der Reihenfolge der Pins
    pub paare: Vec<(String, String)>,
    /// Pins, deren Pad es im Footprint nicht gibt
    pub ohne_pad: Vec<String>,
    /// Pads, auf denen mehrere Pins liegen
    pub doppelt: Vec<String>,
    /// Pads ohne Pin (bleiben unbeschaltet)
    pub frei: Vec<String>,
    /// Einträge in der Liste für Pins, die das Symbol nicht hat
    pub unbekannte_pins: Vec<String>,
}

impl Pruefung {
    /// Keine Fehler? (Freie Pads sind erlaubt, z. B. NC-Pins.)
    pub fn ist_ok(&self) -> bool {
        self.ohne_pad.is_empty() && self.doppelt.is_empty() && self.unbekannte_pins.is_empty()
    }

    /// Kurze Meldungen für die Anzeige.
    pub fn meldungen(&self) -> Vec<String> {
        let mut m = Vec::new();
        for p in &self.ohne_pad {
            m.push(format!("Pin {p}: Pad fehlt im Footprint"));
        }
        for p in &self.doppelt {
            m.push(format!("Pad {p}: mehrere Pins"));
        }
        for p in &self.unbekannte_pins {
            m.push(format!("Pin {p} gibt es im Symbol nicht"));
        }
        if !self.frei.is_empty() {
            m.push(format!("Unbeschaltet: Pad {}", self.frei.join(", ")));
        }
        m
    }
}

/// Belegung prüfen.
pub fn pruefen(symbol: &SymbolDef, footprint: &Footprint, belegung: &Belegung) -> Pruefung {
    let pads = footprint.pad_nummern();
    let mut e = Pruefung::default();
    let mut benutzt: BTreeMap<&str, usize> = BTreeMap::new();
    for pin in &symbol.pins {
        let pad = pad_fuer(&pin.nummer, belegung);
        e.paare.push((pin.nummer.clone(), pad.to_string()));
        if pads.contains(&pad) {
            *benutzt.entry(pad).or_insert(0) += 1;
        } else {
            e.ohne_pad.push(pin.nummer.clone());
        }
    }
    e.doppelt = benutzt
        .iter()
        .filter(|(_, n)| **n > 1)
        .map(|(p, _)| p.to_string())
        .collect();
    e.frei = pads
        .iter()
        .filter(|p| !benutzt.contains_key(*p))
        .map(|p| p.to_string())
        .collect();
    e.unbekannte_pins = belegung
        .keys()
        .filter(|k| !symbol.pins.iter().any(|p| &p.nummer == *k))
        .cloned()
        .collect();
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::{Pad, PadArt, PadForm};
    use crate::geometrie::{Laenge, Punkt};
    use crate::modell::PinDef;

    fn symbol(pins: &[&str]) -> SymbolDef {
        SymbolDef {
            name: "s".into(),
            pins: pins
                .iter()
                .map(|n| PinDef {
                    nummer: n.to_string(),
                    ..PinDef::default()
                })
                .collect(),
            kennbuchstabe: String::new(),
            art: Default::default(),
            grafik: Vec::new(),
            quelle: None,
            verbunden: Vec::new(),
            einpolig: false,
        }
    }

    fn footprint(pads: &[&str]) -> Footprint {
        let pad = |n: &&str| Pad {
            nummer: n.to_string(),
            position: Punkt::default(),
            groesse: Punkt::mm(1, 1),
            form: PadForm::Rund,
            art: PadArt::Smd,
        };
        Footprint {
            name: "f".into(),
            pads: pads.iter().map(pad).collect(),
            courtyard: (Punkt::mm(-1, -1), Punkt::neu(Laenge::mm(1), Laenge::mm(1))),
            ..Footprint::default()
        }
    }

    #[test]
    fn gleiche_nummern_brauchen_keine_liste() {
        let p = pruefen(
            &symbol(&["1", "2"]),
            &footprint(&["1", "2"]),
            &Belegung::new(),
        );
        assert!(p.ist_ok());
        assert_eq!(p.paare[1], ("2".into(), "2".into()));
        assert!(p.frei.is_empty());
    }

    #[test]
    fn led_kathode_auf_pad_1() {
        let s = symbol(&["A", "K"]);
        let f = footprint(&["1", "2"]);
        let b = vorschlag(&s, &f);
        assert_eq!(b.get("K").map(String::as_str), Some("1"));
        assert_eq!(b.get("A").map(String::as_str), Some("2"));
        assert!(pruefen(&s, &f, &b).ist_ok());
    }

    #[test]
    fn transistor_der_reihe_nach() {
        let s = symbol(&["B", "C", "E"]);
        let b = vorschlag(&s, &footprint(&["1", "2", "3"]));
        assert_eq!(b.len(), 3);
        assert_eq!(b["B"], "1");
        assert_eq!(b["E"], "3");
    }

    #[test]
    fn fehler_werden_gemeldet() {
        let s = symbol(&["1", "2", "3"]);
        let f = footprint(&["1", "2", "4"]);
        let mut b = Belegung::new();
        b.insert("2".into(), "1".into());
        b.insert("9".into(), "4".into());
        let p = pruefen(&s, &f, &b);
        assert!(!p.ist_ok());
        assert_eq!(p.ohne_pad, vec!["3"]);
        assert_eq!(p.doppelt, vec!["1"]);
        assert_eq!(p.frei, vec!["2", "4"]);
        assert_eq!(p.unbekannte_pins, vec!["9"]);
        assert_eq!(p.meldungen().len(), 4);
    }
}
