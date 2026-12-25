//! Kupferflächen ausgeben (Gerber): Fläche zeichnen, fremde Netze mit
//! Abstand aussparen (Polarität „löschen“), danach normales Kupfer darüber.
//!
//! ```text
//!  1. LPD  Rechteck der Fläche        ██████████
//!  2. LPC  fremdes Kupfer + Abstand   ███    ███
//!  3. LPD  Pads, Bahnen, Vias         ██ ▪  ████
//! ```
//!
//! Vereinfachung: Pads desselben Netzes sind voll angebunden (keine
//! Wärmefallen), Inseln ohne Verbindung werden nicht entfernt.

use ecad_core::{Kupferlage, Laenge, Platine, Punkt};

use crate::fertigung::{blende, pads};
use crate::gerber::{Blende, Gerber};
use crate::isolation::forderung;
use crate::kupfer::flaeche_geo;

/// Abstand zwischen Fläche (Netz `a`) und fremdem Kupfer (Netz `b`) in nm.
fn abstand(platine: &Platine, a: &str, b: &str) -> i64 {
    let mm = forderung(platine, a, b).map_or(0.0, |f| f.mindestabstand);
    Laenge::mm_f(mm).0.max(platine.regeln.abstand.0)
}

/// Alle Flächen einer Lage in die Gerber-Datei.
pub(crate) fn flaechen_gerber(g: &mut Gerber, platine: &Platine, lage: Kupferlage) {
    let alle_pads = pads(platine);
    for f in platine.flaechen.iter().filter(|f| f.lage == lage) {
        let crate::geometrie::Geo::Feld(a, b) = flaeche_geo(platine, f) else {
            continue;
        };
        let e = [(a.0, a.1), (b.0, a.1), (b.0, b.1), (a.0, b.1)];
        let ecken: Vec<Punkt> = e.iter().map(|(x, y)| Punkt::mm_f(*x, *y)).collect();
        g.loeschen(false);
        g.flaeche(&ecken);
        g.loeschen(true);
        for p in alle_pads
            .iter()
            .filter(|p| p.lagen.contains(&lage) && p.netz != f.netz)
        {
            let c = abstand(platine, &f.netz, &p.netz);
            g.stempeln(blende(p, c), p.mitte);
        }
        for bahn in platine
            .bahnen
            .iter()
            .filter(|x| x.lage == lage && x.netz != f.netz)
        {
            let c = abstand(platine, &f.netz, &bahn.netz);
            g.linie(bahn.breite.0 + 2 * c, &bahn.punkte);
        }
        for v in platine.vias.iter().filter(|v| v.netz != f.netz) {
            let c = abstand(platine, &f.netz, &v.netz);
            g.stempeln(Blende::Kreis(v.durchmesser.0 + 2 * c), v.position);
        }
        g.loeschen(false);
    }
}

/// Aussparung in einer Fläche (für die Anzeige), Maße in mm.
#[derive(Debug, Clone, PartialEq)]
pub enum Aussparung {
    Rechteck((f64, f64), (f64, f64)),
    Kreis((f64, f64), f64),
    /// Linienzug mit Breite
    Zug(Vec<(f64, f64)>, f64),
}

/// Rechteck in mm: Ecke oben links, Ecke unten rechts.
pub type RechteckMm = ((f64, f64), (f64, f64));

/// Rechteck der Fläche und alle Aussparungen (fremde Netze + Abstand).
pub fn flaeche_mit_aussparungen(
    platine: &Platine,
    f: &ecad_core::Kupferflaeche,
) -> (RechteckMm, Vec<Aussparung>) {
    let rechteck = match flaeche_geo(platine, f) {
        crate::geometrie::Geo::Feld(a, b) => (a, b),
        _ => ((0.0, 0.0), (0.0, 0.0)),
    };
    let mm = |p: Punkt| (p.x.als_mm(), p.y.als_mm());
    let mut liste = Vec::new();
    for p in pads(platine)
        .iter()
        .filter(|p| p.lagen.contains(&f.lage) && p.netz != f.netz)
    {
        let c = abstand(platine, &f.netz, &p.netz) as f64 / 1e6;
        let (w, h) = (p.breite as f64 / 2e6 + c, p.hoehe as f64 / 2e6 + c);
        let m = mm(p.mitte);
        liste.push(match p.form {
            ecad_core::footprint::PadForm::Rund => Aussparung::Kreis(m, w),
            _ => Aussparung::Rechteck((m.0 - w, m.1 - h), (m.0 + w, m.1 + h)),
        });
    }
    for b in platine
        .bahnen
        .iter()
        .filter(|x| x.lage == f.lage && x.netz != f.netz)
    {
        let c = abstand(platine, &f.netz, &b.netz) as f64 / 1e6;
        liste.push(Aussparung::Zug(
            b.punkte.iter().map(|p| mm(*p)).collect(),
            b.breite.als_mm() + 2.0 * c,
        ));
    }
    for v in platine.vias.iter().filter(|v| v.netz != f.netz) {
        let c = abstand(platine, &f.netz, &v.netz) as f64 / 1e6;
        liste.push(Aussparung::Kreis(
            mm(v.position),
            v.durchmesser.als_mm() / 2.0 + c,
        ));
    }
    (rechteck, liste)
}
