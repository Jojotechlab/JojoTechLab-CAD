//! Kupfer auf der Platine: Leiterbahnen, Vias, Lagen, Breiten pro Netz.
//!
//! ```text
//!  Oben  ════════●          Leiterbahn (Linienzug) auf einer Lage
//!                ║  Via     verbindet alle Lagen an einer Stelle
//!  Unten         ●═══════
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Punkt};

/// Eine Kupferlage.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Kupferlage {
    /// Oberseite (Bestückungsseite)
    #[default]
    Oben,
    /// Innenlage 1 oder 2 (nur bei 4 Lagen)
    Innen1,
    Innen2,
    /// Unterseite (Lötseite)
    Unten,
}

impl Kupferlage {
    pub fn name(self) -> &'static str {
        match self {
            Kupferlage::Oben => "Oben",
            Kupferlage::Innen1 => "Innen 1",
            Kupferlage::Innen2 => "Innen 2",
            Kupferlage::Unten => "Unten",
        }
    }

    /// Lagen einer Platine mit `anzahl` Kupferlagen (1, 2 oder 4).
    pub fn alle(anzahl: u8) -> Vec<Kupferlage> {
        match anzahl {
            0 | 1 => vec![Kupferlage::Oben],
            2 | 3 => vec![Kupferlage::Oben, Kupferlage::Unten],
            _ => vec![
                Kupferlage::Oben,
                Kupferlage::Innen1,
                Kupferlage::Innen2,
                Kupferlage::Unten,
            ],
        }
    }

    /// Nächste Lage (für den Lagenwechsel mit Via).
    pub fn andere(self, anzahl: u8) -> Kupferlage {
        let alle = Kupferlage::alle(anzahl);
        let i = alle.iter().position(|l| *l == self).unwrap_or(0);
        alle[(i + 1) % alle.len()]
    }
}

/// Eine Leiterbahn: Linienzug auf einer Lage, gehört zu einem Netz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leiterbahn {
    pub netz: String,
    pub lage: Kupferlage,
    pub breite: Laenge,
    /// Mindestens 2 Punkte
    pub punkte: Vec<Punkt>,
}

impl Leiterbahn {
    /// Alle Teilstücke (Start, Ende).
    pub fn strecken(&self) -> impl Iterator<Item = (Punkt, Punkt)> + '_ {
        self.punkte.windows(2).map(|w| (w[0], w[1]))
    }

    /// Länge in mm.
    pub fn laenge_mm(&self) -> f64 {
        self.strecken()
            .map(|(a, b)| {
                let (dx, dy) = ((b.x - a.x).als_mm(), (b.y - a.y).als_mm());
                (dx * dx + dy * dy).sqrt()
            })
            .sum()
    }
}

/// Kupferfläche (z. B. Masse): Rechteck auf einer Lage, gehört zu einem Netz.
/// Kupfer anderer Netze wird beim Ausgeben mit Abstand ausgespart,
/// Pads desselben Netzes werden voll angebunden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kupferflaeche {
    pub netz: String,
    pub lage: Kupferlage,
    /// Ecke oben links, Ecke unten rechts
    pub ecken: (Punkt, Punkt),
}

/// Durchkontaktierung: verbindet alle Lagen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Via {
    pub netz: String,
    pub position: Punkt,
    /// Außendurchmesser (Kupferring)
    pub durchmesser: Laenge,
    pub bohrung: Laenge,
}

/// Regeln für Kupfer: Standardwerte, Breite pro Netz und Grenzen für den DRC.
/// Fehlende Felder in alten Dateien bekommen den Standardwert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kupferregeln {
    /// Standard-Breite einer Leiterbahn (0,25 mm)
    pub bahnbreite: Laenge,
    /// Via: Außendurchmesser (0,8 mm) und Bohrung (0,4 mm)
    pub via_durchmesser: Laenge,
    pub via_bohrung: Laenge,
    /// Abweichende Breite pro Netz, z. B. Versorgung breiter
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub breiten: BTreeMap<String, Laenge>,
    /// DRC: kleinster Abstand zwischen Kupfer verschiedener Netze (0,2 mm)
    pub abstand: Laenge,
    /// DRC: schmalste erlaubte Bahn (0,15 mm)
    pub min_breite: Laenge,
    /// DRC: Abstand Kupfer zum Platinenrand (0,3 mm)
    pub rand: Laenge,
    /// DRC: kleinster Restring an Vias (0,15 mm)
    pub restring: Laenge,
    /// DRC: kleinste Bohrung (0,3 mm)
    pub min_bohrung: Laenge,
    /// Spannung pro Netz in ganzen Volt (Effektivwert bzw. Gleichspannung).
    /// Fehlt ein Netz, gilt 0 V. Daraus prüft der DRC Luft- und Kriechstrecken.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub spannungen: BTreeMap<String, u32>,
}

impl Default for Kupferregeln {
    /// Werte, die jeder Platinen-Hersteller schafft (auch für Hobby).
    fn default() -> Kupferregeln {
        Kupferregeln {
            bahnbreite: Laenge::mm_f(0.25),
            via_durchmesser: Laenge::mm_f(0.8),
            via_bohrung: Laenge::mm_f(0.4),
            breiten: BTreeMap::new(),
            abstand: Laenge::mm_f(0.2),
            min_breite: Laenge::mm_f(0.15),
            rand: Laenge::mm_f(0.3),
            restring: Laenge::mm_f(0.15),
            min_bohrung: Laenge::mm_f(0.3),
            spannungen: BTreeMap::new(),
        }
    }
}

impl Kupferregeln {
    /// Breite für ein Netz (eigene oder Standard).
    pub fn breite_fuer(&self, netz: &str) -> Laenge {
        self.breiten.get(netz).copied().unwrap_or(self.bahnbreite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lagen_und_wechsel() {
        assert_eq!(Kupferlage::alle(2).len(), 2);
        assert_eq!(Kupferlage::Oben.andere(2), Kupferlage::Unten);
        assert_eq!(Kupferlage::Unten.andere(2), Kupferlage::Oben);
        assert_eq!(Kupferlage::Oben.andere(1), Kupferlage::Oben);
        assert_eq!(Kupferlage::Oben.andere(4), Kupferlage::Innen1);
    }

    #[test]
    fn breite_pro_netz() {
        let mut r = Kupferregeln::default();
        r.breiten.insert("VCC".into(), Laenge::mm(1));
        assert_eq!(r.breite_fuer("VCC"), Laenge::mm(1));
        assert_eq!(r.breite_fuer("X"), Laenge::mm_f(0.25));
    }

    #[test]
    fn alte_regeln_bekommen_drc_werte() {
        // Stand P4: ohne DRC-Felder
        let alt = r#"{"bahnbreite":250000,"via_durchmesser":800000,"via_bohrung":400000}"#;
        let r: Kupferregeln = serde_json::from_str(alt).unwrap();
        assert_eq!(r.abstand, Laenge::mm_f(0.2));
        assert_eq!(r.min_bohrung, Laenge::mm_f(0.3));
    }

    #[test]
    fn bahn_laenge() {
        let b = Leiterbahn {
            netz: "A".into(),
            lage: Kupferlage::Oben,
            breite: Laenge::mm_f(0.25),
            punkte: vec![Punkt::mm(0, 0), Punkt::mm(3, 4), Punkt::mm(3, 10)],
        };
        assert!((b.laenge_mm() - 11.0).abs() < 1e-9);
        let t = serde_json::to_string(&b).unwrap();
        assert!(t.contains("\"lage\":\"oben\""));
    }
}
