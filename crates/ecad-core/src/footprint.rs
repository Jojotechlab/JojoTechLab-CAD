//! Footprint: die Fläche eines Bauteils auf der Platine.
//!
//! Ein Footprint hat:
//! - Pads (Lötflächen), SMD oder THT (mit Bohrung)
//! - Bestückungsdruck (weiße Linien auf der Platine)
//! - Umriss des Körpers (Fertigungslage, echte Größe)
//! - Courtyard (Sperrfläche: hier darf kein anderes Bauteil hin)
//!
//! Koordinaten relativ zum Ursprung des Footprints, Y nach unten.
//! Längen in nm wie im ganzen Kern.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Punkt};
use crate::grafik::Form;

/// Form eines Pads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PadForm {
    /// Kreis (Breite = Durchmesser, Höhe wird ignoriert)
    #[default]
    Rund,
    /// Rechteck, z. B. Pad 1 bei THT-Bauteilen
    Rechteck,
    /// Langloch-Form: Rechteck mit Halbkreisen an den Enden
    Oval,
    /// Rechteck mit runden Ecken (typisch für SMD)
    Abgerundet,
}

impl PadForm {
    pub fn name(self) -> &'static str {
        match self {
            PadForm::Rund => "rund",
            PadForm::Rechteck => "eckig",
            PadForm::Oval => "oval",
            PadForm::Abgerundet => "abgerundet",
        }
    }
}

/// Art des Pads: durchgesteckt (THT) oder oben aufgelötet (SMD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum PadArt {
    /// Durchsteckmontage, Bohrung mit Durchmesser, durchkontaktiert
    Tht { bohrung: Laenge },
    /// Oberflächenmontage, nur auf der Oberseite
    Smd,
}

impl PadArt {
    pub fn ist_smd(self) -> bool {
        matches!(self, PadArt::Smd)
    }

    /// Bohrung in nm (0 bei SMD).
    pub fn bohrung(self) -> Laenge {
        match self {
            PadArt::Tht { bohrung } => bohrung,
            PadArt::Smd => Laenge::NULL,
        }
    }
}

/// Eine Lötfläche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pad {
    /// Pad-Nummer, z. B. "1". Mehrere Pads dürfen dieselbe Nummer haben
    /// (z. B. Kühlfahne), sie gehören dann zum selben Netz.
    pub nummer: String,
    /// Mitte des Pads
    pub position: Punkt,
    /// Breite (x) und Höhe (y) des Pads
    pub groesse: Punkt,
    pub form: PadForm,
    #[serde(flatten)]
    pub art: PadArt,
}

impl Pad {
    /// Linke obere und rechte untere Ecke.
    pub fn grenzen(&self) -> (Punkt, Punkt) {
        let halb = Punkt::neu(Laenge(self.groesse.x.0 / 2), Laenge(self.groesse.y.0 / 2));
        (self.position - halb, self.position + halb)
    }
}

/// Ein Footprint (Gehäuse auf der Platine).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Footprint {
    /// Eindeutiger Name, z. B. "DIP-8"
    pub name: String,
    /// Kurze Beschreibung, z. B. "DIL-Gehäuse, 8 Pins, 7,62 mm breit"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub beschreibung: String,
    pub pads: Vec<Pad>,
    /// Bestückungsdruck (Siebdruck, weiß)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub druck: Vec<Form>,
    /// Körperumriss in echter Größe (Fertigungslage)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub umriss: Vec<Form>,
    /// Sperrfläche (Courtyard) als Rechteck: Ecke oben links, unten rechts
    pub courtyard: (Punkt, Punkt),
    /// Bauhöhe über der Platine (für 3D-Export später), 0 = unbekannt
    #[serde(default, skip_serializing_if = "laenge_null")]
    pub hoehe: Laenge,
}

fn laenge_null(l: &Laenge) -> bool {
    *l == Laenge::NULL
}

/// Problem in einem Footprint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FootprintFehler {
    NameLeer,
    KeinePads,
    /// Pad mit Breite oder Höhe 0
    PadZuKlein(String),
    /// Bohrung größer oder gleich Pad: kein Kupferring
    BohrungZuGross(String),
    /// Pad ragt aus dem Courtyard heraus
    PadAusserhalb(String),
}

impl fmt::Display for FootprintFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FootprintFehler::NameLeer => write!(f, "Footprint hat keinen Namen"),
            FootprintFehler::KeinePads => write!(f, "Footprint hat keine Pads"),
            FootprintFehler::PadZuKlein(n) => write!(f, "Pad {n}: Breite oder Höhe ist 0"),
            FootprintFehler::BohrungZuGross(n) => {
                write!(f, "Pad {n}: Bohrung ist nicht kleiner als das Pad")
            }
            FootprintFehler::PadAusserhalb(n) => {
                write!(f, "Pad {n} liegt außerhalb der Sperrfläche")
            }
        }
    }
}

impl Footprint {
    /// Erstes Pad mit dieser Nummer.
    pub fn pad(&self, nummer: &str) -> Option<&Pad> {
        self.pads.iter().find(|p| p.nummer == nummer)
    }

    /// Alle Pad-Nummern, ohne doppelte, in der Reihenfolge der Pads.
    pub fn pad_nummern(&self) -> Vec<&str> {
        let mut liste: Vec<&str> = Vec::new();
        for p in &self.pads {
            if !liste.contains(&p.nummer.as_str()) {
                liste.push(&p.nummer);
            }
        }
        liste
    }

    /// Hat der Footprint SMD-Pads?
    pub fn ist_smd(&self) -> bool {
        self.pads.iter().any(|p| p.art.ist_smd())
    }

    /// Anzahl Bohrungen nach Durchmesser (für die Bohrdatei später).
    pub fn bohrungen(&self) -> BTreeMap<Laenge, usize> {
        let mut liste = BTreeMap::new();
        for p in &self.pads {
            if let PadArt::Tht { bohrung } = p.art {
                *liste.entry(bohrung).or_insert(0) += 1;
            }
        }
        liste
    }

    /// Umgebendes Rechteck über Pads, Druck, Umriss und Courtyard.
    pub fn grenzen(&self) -> (Punkt, Punkt) {
        let mut ecken = vec![self.courtyard.0, self.courtyard.1];
        for p in &self.pads {
            let (a, b) = p.grenzen();
            ecken.extend([a, b]);
        }
        for f in self.druck.iter().chain(&self.umriss) {
            let (a, b) = f.grenzen();
            ecken.extend([a, b]);
        }
        let min = Punkt::neu(
            ecken.iter().map(|p| p.x).min().unwrap_or_default(),
            ecken.iter().map(|p| p.y).min().unwrap_or_default(),
        );
        let max = Punkt::neu(
            ecken.iter().map(|p| p.x).max().unwrap_or_default(),
            ecken.iter().map(|p| p.y).max().unwrap_or_default(),
        );
        (min, max)
    }

    /// Footprint auf Fehler prüfen. Leere Liste = in Ordnung.
    pub fn pruefen(&self) -> Vec<FootprintFehler> {
        let mut fehler = Vec::new();
        if self.name.trim().is_empty() {
            fehler.push(FootprintFehler::NameLeer);
        }
        if self.pads.is_empty() {
            fehler.push(FootprintFehler::KeinePads);
        }
        let (c0, c1) = self.courtyard;
        for p in &self.pads {
            let n = p.nummer.clone();
            let kleinste = if p.form == PadForm::Rund {
                p.groesse.x
            } else {
                p.groesse.x.min(p.groesse.y)
            };
            if p.groesse.x.0 <= 0 || (p.form != PadForm::Rund && p.groesse.y.0 <= 0) {
                fehler.push(FootprintFehler::PadZuKlein(n));
                continue;
            }
            if p.art.bohrung() >= kleinste {
                fehler.push(FootprintFehler::BohrungZuGross(n.clone()));
            }
            let (a, b) = p.grenzen();
            if a.x < c0.x || a.y < c0.y || b.x > c1.x || b.y > c1.y {
                fehler.push(FootprintFehler::PadAusserhalb(n));
            }
        }
        fehler
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tht(nummer: &str, x: f64, form: PadForm) -> Pad {
        Pad {
            nummer: nummer.into(),
            position: Punkt::mm_f(x, 0.0),
            groesse: Punkt::mm_f(1.6, 1.6),
            form,
            art: PadArt::Tht {
                bohrung: Laenge::mm_f(0.8),
            },
        }
    }

    fn zweipol() -> Footprint {
        Footprint {
            name: "Test".into(),
            pads: vec![
                tht("1", 0.0, PadForm::Rechteck),
                tht("2", 2.54, PadForm::Rund),
            ],
            courtyard: (Punkt::mm_f(-1.5, -1.5), Punkt::mm_f(4.0, 1.5)),
            ..Footprint::default()
        }
    }

    #[test]
    fn gueltiger_footprint_hat_keine_fehler() {
        let fp = zweipol();
        assert!(fp.pruefen().is_empty());
        assert_eq!(fp.pad_nummern(), vec!["1", "2"]);
        assert!(!fp.ist_smd());
        assert_eq!(fp.bohrungen().get(&Laenge::mm_f(0.8)), Some(&2));
    }

    #[test]
    fn fehler_werden_gefunden() {
        let mut fp = zweipol();
        fp.name.clear();
        fp.pads[0].art = PadArt::Tht {
            bohrung: Laenge::mm_f(1.6),
        };
        fp.pads[1].position = Punkt::mm(10, 0);
        let f = fp.pruefen();
        assert!(f.contains(&FootprintFehler::NameLeer));
        assert!(f.contains(&FootprintFehler::BohrungZuGross("1".into())));
        assert!(f.contains(&FootprintFehler::PadAusserhalb("2".into())));
    }

    #[test]
    fn json_hin_und_zurueck() {
        let fp = zweipol();
        let text = serde_json::to_string(&fp).unwrap();
        assert!(text.contains("\"art\":\"tht\""));
        let zurueck: Footprint = serde_json::from_str(&text).unwrap();
        assert_eq!(zurueck, fp);
    }

    #[test]
    fn grenzen_umfassen_alles() {
        let fp = zweipol();
        let (a, b) = fp.grenzen();
        assert_eq!(a, Punkt::mm_f(-1.5, -1.5));
        assert_eq!(b, Punkt::mm_f(4.0, 1.5));
    }
}
