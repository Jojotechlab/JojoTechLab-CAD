//! Kupfer-Verbindungen: Was ist durch Leiterbahnen und Vias schon verbunden?
//!
//! Regeln (vereinfacht, alles als Rechteck/Linie mit Breite):
//! - Bahn ↔ Bahn: gleiche Lage und Abstand ≤ halbe Breiten (berühren/kreuzen)
//! - Bahn ↔ Pad: Pad liegt auf der Lage (THT: alle Lagen, SMD: eine Seite)
//! - Bahn/Pad ↔ Via: Via verbindet alle Lagen
//!
//! Treffen zwei Netze im selben Kupfer zusammen, ist das ein Kurzschluss.

use std::collections::{BTreeMap, BTreeSet};

use ecad_core::{Kupferlage, Platine, Punkt};

use crate::geometrie::{Geo, beruehren, kasten, mm, nahe_paare};
use crate::netze_gruppen::Gruppen;

/// Ein Stück Kupfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Element {
    /// Teil-Index, Pad-Index im Footprint
    Pad(usize, usize),
    Bahn(usize),
    Via(usize),
    /// Kupferfläche: verbindet nur Kupfer desselben Netzes
    Flaeche(usize),
}

/// Kupfer als Geometrie in mm (für Abstände).
pub(crate) struct Form {
    pub netz: String,
    /// Lagen, auf denen das Element liegt
    pub lagen: Vec<Kupferlage>,
    pub art: Geo,
}

/// Alle Kupfer-Elemente der Platine mit Form.
pub(crate) fn formen(platine: &Platine) -> Vec<(Element, Form)> {
    let mut liste = Vec::new();
    let alle = Kupferlage::alle(platine.lagen);
    for (ti, t) in platine.teile.iter().enumerate() {
        let Some(fp) = platine.footprint_von(t) else {
            continue;
        };
        for (pi, pad) in fp.pads.iter().enumerate() {
            let (a, b) = pad.grenzen();
            let (a, b) = (mm(t.lage.anwenden(a)), mm(t.lage.anwenden(b)));
            let lagen = if !pad.art.ist_smd() {
                alle.clone()
            } else if t.unten {
                vec![Kupferlage::Unten]
            } else {
                vec![Kupferlage::Oben]
            };
            let netz = t.netze.get(&pad.nummer).cloned().unwrap_or_default();
            let feld = Geo::Feld((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
            liste.push((
                Element::Pad(ti, pi),
                Form {
                    netz,
                    lagen,
                    art: feld,
                },
            ));
        }
    }
    for (i, b) in platine.bahnen.iter().enumerate() {
        let zug = Geo::Zug(b.punkte.iter().map(|p| mm(*p)).collect(), b.breite.als_mm());
        let form = Form {
            netz: b.netz.clone(),
            lagen: vec![b.lage],
            art: zug,
        };
        liste.push((Element::Bahn(i), form));
    }
    for (i, v) in platine.vias.iter().enumerate() {
        let rund = Geo::Rund(mm(v.position), v.durchmesser.als_mm() / 2.0);
        let form = Form {
            netz: v.netz.clone(),
            lagen: alle.clone(),
            art: rund,
        };
        liste.push((Element::Via(i), form));
    }
    for (i, f) in platine.flaechen.iter().enumerate() {
        let form = Form {
            netz: f.netz.clone(),
            lagen: vec![f.lage],
            art: flaeche_geo(platine, f),
        };
        liste.push((Element::Flaeche(i), form));
    }
    liste
}

/// Fläche als Rechteck in mm, um den Randabstand nach innen gerückt
/// und auf die Platine begrenzt.
pub(crate) fn flaeche_geo(platine: &Platine, f: &ecad_core::Kupferflaeche) -> Geo {
    let r = platine.regeln.rand.als_mm();
    let (a, b) = (mm(f.ecken.0), mm(f.ecken.1));
    let (u0, u1) = (mm(platine.umriss.0), mm(platine.umriss.1));
    let x0 = a.0.min(b.0).max(u0.0.min(u1.0) + r);
    let y0 = a.1.min(b.1).max(u0.1.min(u1.1) + r);
    let x1 = a.0.max(b.0).min(u0.0.max(u1.0) - r);
    let y1 = a.1.max(b.1).min(u0.1.max(u1.1) - r);
    Geo::Feld((x0, y0), (x1.max(x0), y1.max(y0)))
}

/// Ergebnis: Elemente mit Gruppen-Nummer (gleiche Nummer = verbunden).
pub struct Kupfer {
    pub elemente: Vec<Element>,
    pub gruppe: Vec<usize>,
    /// Kurzschlüsse: Netze, die im Kupfer zusammenhängen
    pub kurzschluesse: Vec<Vec<String>>,
}

impl Kupfer {
    /// Gruppe eines Pads.
    pub fn gruppe_von_pad(&self, teil: usize, pad: usize) -> Option<usize> {
        let i = self
            .elemente
            .iter()
            .position(|e| *e == Element::Pad(teil, pad))?;
        Some(self.gruppe[i])
    }
}

/// Verbindungen im Kupfer berechnen.
pub fn kupfer(platine: &Platine) -> Kupfer {
    let formen = formen(platine);
    let n = formen.len();
    let mut g = Gruppen::neu(n);
    let kaesten: Vec<_> = formen.iter().map(|(_, f)| kasten(&f.art)).collect();
    for (i, j) in nahe_paare(&kaesten, 0.0) {
        let ((ei, a), (ej, b)) = (&formen[i], &formen[j]);
        // Zwei Pads verbinden sich nie direkt (nur über Kupfer dazwischen)
        if matches!((ei, ej), (Element::Pad(..), Element::Pad(..))) {
            continue;
        }
        // Fläche: fremde Netze werden ausgespart, also nie Kurzschluss
        let flaeche = matches!(ei, Element::Flaeche(_)) || matches!(ej, Element::Flaeche(_));
        if flaeche && a.netz != b.netz {
            continue;
        }
        if a.lagen.iter().any(|l| b.lagen.contains(l)) && beruehren(&a.art, &b.art) {
            g.verbinden(i, j);
        }
    }
    let gruppe: Vec<usize> = (0..n).map(|i| g.wurzel(i)).collect();
    // Netze pro Gruppe sammeln: mehr als eins = Kurzschluss
    let mut netze: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    for (w, (_, form)) in gruppe.iter().zip(&formen) {
        if !form.netz.is_empty() {
            netze.entry(*w).or_default().insert(&form.netz);
        }
    }
    let kurz: BTreeSet<Vec<String>> = netze
        .into_values()
        .filter(|n| n.len() > 1)
        .map(|n| n.into_iter().map(str::to_string).collect())
        .collect();
    Kupfer {
        elemente: formen.into_iter().map(|(e, _)| e).collect(),
        gruppe,
        kurzschluesse: kurz.into_iter().collect(),
    }
}

/// Richtung auf 0°, 45° oder 90° einrasten (wie beim Routen üblich).
pub fn winkel45(von: Punkt, nach: Punkt) -> Punkt {
    let (dx, dy) = (nach.x.0 - von.x.0, nach.y.0 - von.y.0);
    let (ax, ay) = (dx.abs(), dy.abs());
    if ax > 2 * ay {
        Punkt::neu(nach.x, von.y)
    } else if ay > 2 * ax {
        Punkt::neu(von.x, nach.y)
    } else {
        let d = (ax + ay) / 2;
        Punkt::neu(
            ecad_core::Laenge(von.x.0 + d * dx.signum()),
            ecad_core::Laenge(von.y.0 + d * dy.signum()),
        )
    }
}
