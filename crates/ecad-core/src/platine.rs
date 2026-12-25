//! Platine: Umriss, gesetzte Footprints und Netze an den Pads.
//!
//! Die Platine gehört zum Projekt (`Projekt::platine`). Sie wird aus dem
//! Schaltplan übernommen (`modul_platine::uebernahme`): jedes Bauteil
//! bekommt einen Footprint, jedes Pad den Namen seines Netzes.
//!
//! ```text
//!  Schaltplan                       Platine
//!  -R1:1 ── Netz(-R1:1) ── -P1:A    [-R1] Pad 1 ┄┄┄┄ Pad 2 [-P1]
//!                                          (Luftlinie)
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::footprint::{Footprint, Pad};
use crate::geometrie::{Laenge, Lage, Punkt};
use crate::kupfer::{Kupferflaeche, Kupferregeln, Leiterbahn, Via};
use crate::modell::Id;

/// Ein Footprint auf der Platine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatinenTeil {
    /// Kennzeichen wie im Schaltplan, z. B. "-R1"
    pub kennzeichen: String,
    /// Name des Footprints (in `Platine::footprints`)
    pub footprint: String,
    /// Position und Drehung (Mitte des Footprints)
    pub lage: Lage,
    /// Auf der Unterseite bestückt (kommt in P3)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unten: bool,
    /// Pad-Nummer → Netzname. Pads ohne Eintrag sind unbeschaltet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub netze: BTreeMap<String, String>,
}

/// Die Leiterplatte eines Projekts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Platine {
    /// Umriss als Rechteck: Ecke oben links, Ecke unten rechts
    pub umriss: (Punkt, Punkt),
    /// Dicke der Platine (Standard 1,6 mm)
    pub dicke: Laenge,
    /// Anzahl Kupferlagen (Standard 2)
    pub lagen: u8,
    /// Blätter, deren Bauteile auf die Platine kommen (leer = alle)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blaetter: Vec<Id>,
    /// Benutzte Footprints, Kopie aus der Bibliothek (Datei bleibt vollständig)
    #[serde(default)]
    pub footprints: BTreeMap<String, Footprint>,
    #[serde(default)]
    pub teile: Vec<PlatinenTeil>,
    /// Leiterbahnen (P4)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bahnen: Vec<Leiterbahn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vias: Vec<Via>,
    /// Kupferflächen (z. B. Masse)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flaechen: Vec<Kupferflaeche>,
    /// Breiten und Via-Maße
    #[serde(default)]
    pub regeln: Kupferregeln,
}

impl Default for Platine {
    /// Leere Platine 100 × 80 mm, 1,6 mm dick, 2 Lagen.
    fn default() -> Platine {
        Platine {
            umriss: (Punkt::mm(0, 0), Punkt::mm(100, 80)),
            dicke: Laenge::mm_f(1.6),
            lagen: 2,
            blaetter: Vec::new(),
            footprints: BTreeMap::new(),
            teile: Vec::new(),
            bahnen: Vec::new(),
            vias: Vec::new(),
            flaechen: Vec::new(),
            regeln: Kupferregeln::default(),
        }
    }
}

/// Ein Pad auf der Platine (Lage schon angewendet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatinenPad<'a> {
    pub kennzeichen: &'a str,
    pub pad: &'a Pad,
    /// Mitte des Pads auf der Platine
    pub position: Punkt,
    /// Netzname ("" = unbeschaltet)
    pub netz: &'a str,
}

impl Platine {
    /// Teil nach Kennzeichen.
    pub fn teil(&self, kennzeichen: &str) -> Option<&PlatinenTeil> {
        self.teile.iter().find(|t| t.kennzeichen == kennzeichen)
    }

    /// Footprint eines Teils.
    pub fn footprint_von(&self, teil: &PlatinenTeil) -> Option<&Footprint> {
        self.footprints.get(&teil.footprint)
    }

    /// Alle Pads aller Teile mit Position auf der Platine und Netz.
    pub fn pads(&self) -> Vec<PlatinenPad<'_>> {
        let mut liste = Vec::new();
        for t in &self.teile {
            let Some(fp) = self.footprint_von(t) else {
                continue;
            };
            for pad in &fp.pads {
                liste.push(PlatinenPad {
                    kennzeichen: &t.kennzeichen,
                    pad,
                    position: t.lage.anwenden(pad.position),
                    netz: t.netze.get(&pad.nummer).map(String::as_str).unwrap_or(""),
                });
            }
        }
        liste
    }

    /// Netzname → Anschlüsse "-R1:1" (Pad), sortiert.
    pub fn netze(&self) -> BTreeMap<String, Vec<String>> {
        let mut netze: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for t in &self.teile {
            for (pad, netz) in &t.netze {
                netze
                    .entry(netz.clone())
                    .or_default()
                    .push(format!("{}:{pad}", t.kennzeichen));
            }
        }
        for liste in netze.values_mut() {
            liste.sort();
        }
        netze
    }

    /// Breite und Höhe in mm (für die Anzeige).
    pub fn groesse_mm(&self) -> (f64, f64) {
        let (a, b) = self.umriss;
        ((b.x - a.x).als_mm(), (b.y - a.y).als_mm())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::{PadArt, PadForm};

    fn platine() -> Platine {
        let pad = |nr: &str, x: i64| Pad {
            nummer: nr.into(),
            position: Punkt::mm(x, 0),
            groesse: Punkt::mm(2, 2),
            form: PadForm::Rund,
            art: PadArt::Smd,
        };
        let fp = Footprint {
            name: "Z".into(),
            pads: vec![pad("1", -2), pad("2", 2)],
            courtyard: (Punkt::mm(-4, -2), Punkt::mm(4, 2)),
            ..Footprint::default()
        };
        let teil = |k: &str, x: i64, n1: &str, n2: &str| PlatinenTeil {
            kennzeichen: k.into(),
            footprint: "Z".into(),
            lage: Lage::bei(Punkt::mm(x, 10)),
            unten: false,
            netze: [("1", n1), ("2", n2)]
                .into_iter()
                .filter(|(_, n)| !n.is_empty())
                .map(|(p, n)| (p.to_string(), n.to_string()))
                .collect(),
        };
        let mut p = Platine::default();
        p.footprints.insert("Z".into(), fp);
        p.teile = vec![teil("-R1", 10, "A", "B"), teil("-R2", 30, "B", "")];
        p
    }

    #[test]
    fn pads_mit_lage_und_netz() {
        let p = platine();
        let pads = p.pads();
        assert_eq!(pads.len(), 4);
        assert_eq!(pads[0].position, Punkt::mm(8, 10));
        assert_eq!(pads[1].netz, "B");
        assert_eq!(pads[3].netz, "");
    }

    #[test]
    fn netze_sammeln() {
        let n = platine().netze();
        assert_eq!(n["B"], vec!["-R1:2", "-R2:1"]);
        assert_eq!(n.len(), 2);
    }

    #[test]
    fn json_hin_und_zurueck() {
        let p = platine();
        let t = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Platine>(&t).unwrap(), p);
        assert_eq!(Platine::default().groesse_mm(), (100.0, 80.0));
    }
}
