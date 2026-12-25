//! Platine als 3D-Modell (Etappe P8): Platte + Bauteil-Körper → STEP.
//!
//! - Platte: Umriss × Dicke, grün, mit allen Bohrungen (Pads + Vias)
//! - Bauteil: Umriss des Körpers (sonst Courtyard) × Bauhöhe, oben auf der
//!   Platte oder unten darunter. Ohne Höhe: 2 mm (grau, als Hinweis)
//! - Runder Umriss (ein Kreis, z. B. LED, Elko) → stehender Zylinder
//! - STEP: Y zeigt nach oben → Y wird umgedreht
//!
//! Noch nicht: Kupfer, liegende Zylinder, echte 3D-Modelle der Bauteile.

use ecad_core::grafik::Form;
use ecad_core::{Platine, Punkt};

use crate::step::{Koerper, Quader, Zylinder, step};

const GRUEN: [f64; 3] = [0.05, 0.35, 0.15];
const SCHWARZ: [f64; 3] = [0.12, 0.12, 0.12];
const GRAU: [f64; 3] = [0.6, 0.6, 0.6];
/// Höhe, wenn der Footprint keine hat (mm).
const OHNE_HOEHE: f64 = 2.0;

/// Kleinste/größte Ecke aller Punkte einer Grafik (mm, Y nach unten).
fn grenzen(formen: &[Form]) -> Option<((f64, f64), (f64, f64))> {
    let mut pkt: Vec<Punkt> = Vec::new();
    for f in formen {
        match f {
            Form::Linie { punkte } | Form::Flaeche { punkte } => pkt.extend(punkte),
            Form::Rechteck { a, b } => pkt.extend([*a, *b]),
            Form::Kreis { mitte, radius } | Form::Scheibe { mitte, radius } => {
                pkt.push(Punkt::neu(mitte.x - *radius, mitte.y - *radius));
                pkt.push(Punkt::neu(mitte.x + *radius, mitte.y + *radius));
            }
            Form::Bogen { mitte, start, .. } => {
                let r = (start.x - mitte.x)
                    .als_mm()
                    .hypot((start.y - mitte.y).als_mm());
                let r = ecad_core::Laenge::mm_f(r);
                pkt.push(Punkt::neu(mitte.x - r, mitte.y - r));
                pkt.push(Punkt::neu(mitte.x + r, mitte.y + r));
            }
            Form::Text { .. } => {}
        }
    }
    let (xs, ys): (Vec<f64>, Vec<f64>) = pkt.iter().map(|p| (p.x.als_mm(), p.y.als_mm())).unzip();
    let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
    let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
    (!pkt.is_empty()).then(|| ((min(&xs), min(&ys)), (max(&xs), max(&ys))))
}

/// Bohrungen (Mitte in STEP-Koordinaten, Radius), nur ganz in der Platte.
fn loecher(platine: &Platine, x: [f64; 2], y: [f64; 2]) -> Vec<([f64; 2], f64)> {
    let mut l: Vec<(Punkt, i64)> = crate::fertigung::pads(platine)
        .into_iter()
        .filter(|p| p.bohrung > 0)
        .map(|p| (p.mitte, p.bohrung))
        .collect();
    l.extend(platine.vias.iter().map(|v| (v.position, v.bohrung.0)));
    l.into_iter()
        .map(|(m, d)| ([m.x.als_mm(), -m.y.als_mm()], d as f64 / 2e6))
        .filter(|&(m, r)| m[0] - r > x[0] && m[0] + r < x[1] && m[1] - r > y[0] && m[1] + r < y[1])
        .collect()
}

/// Alle Körper der Platine (mm, Z nach oben, Y nach oben).
pub fn koerper(platine: &Platine) -> Vec<Koerper> {
    let d = platine.dicke.als_mm();
    let (a, b) = platine.umriss;
    let x = [
        a.x.als_mm().min(b.x.als_mm()),
        a.x.als_mm().max(b.x.als_mm()),
    ];
    let y = [
        -a.y.als_mm().max(b.y.als_mm()),
        -a.y.als_mm().min(b.y.als_mm()),
    ];
    let mut liste = vec![Koerper::Quader(Quader {
        name: "Platine".into(),
        min: [
            a.x.als_mm().min(b.x.als_mm()),
            -a.y.als_mm().max(b.y.als_mm()),
            0.0,
        ],
        max: [
            a.x.als_mm().max(b.x.als_mm()),
            -a.y.als_mm().min(b.y.als_mm()),
            d,
        ],
        farbe: GRUEN,
        loecher: loecher(platine, x, y),
    })];
    for t in &platine.teile {
        let Some(fp) = platine.footprint_von(t) else {
            continue;
        };
        let ((x0, y0), (x1, y1)) = grenzen(&fp.umriss).unwrap_or_else(|| {
            let (c0, c1) = fp.courtyard;
            (
                (c0.x.als_mm(), c0.y.als_mm()),
                (c1.x.als_mm(), c1.y.als_mm()),
            )
        });
        // Ecken drehen/spiegeln wie das Teil
        let ecke = |x: f64, y: f64| t.lage.anwenden(Punkt::mm_f(x, y));
        let (p, q) = (ecke(x0, y0), ecke(x1, y1));
        let (xa, xb) = (
            p.x.als_mm().min(q.x.als_mm()),
            p.x.als_mm().max(q.x.als_mm()),
        );
        let (ya, yb) = (
            p.y.als_mm().min(q.y.als_mm()),
            p.y.als_mm().max(q.y.als_mm()),
        );
        let (h, farbe) = if fp.hoehe.0 > 0 {
            (fp.hoehe.als_mm(), SCHWARZ)
        } else {
            (OHNE_HOEHE, GRAU)
        };
        let (z0, z1) = if t.unten { (-h, 0.0) } else { (d, d + h) };
        // Runder Körper: Umriss ist genau ein Kreis
        if let [Form::Kreis { mitte, radius }] = fp.umriss.as_slice() {
            let m = t.lage.anwenden(*mitte);
            liste.push(Koerper::Zylinder(Zylinder {
                name: t.kennzeichen.clone(),
                mitte: [m.x.als_mm(), -m.y.als_mm()],
                radius: radius.als_mm(),
                z: [z0, z1],
                farbe,
            }));
            continue;
        }
        liste.push(Koerper::Quader(Quader {
            name: t.kennzeichen.clone(),
            min: [xa, -yb, z0],
            max: [xb, -ya, z1],
            farbe,
            loecher: Vec::new(),
        }));
    }
    liste
}

/// Platine als STEP-Text.
pub fn platine_step(platine: &Platine, name: &str) -> String {
    step(name, &koerper(platine))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{grundfootprints, platzieren, uebernehmen};
    use ecad_core::Projekt;

    fn platine() -> Platine {
        let mut p = Projekt::neu("Test");
        modul_haus::bastel::beispiel_blatt(&mut p).unwrap();
        let bib = |n: &str| grundfootprints().into_iter().find(|f| f.name == n);
        uebernehmen(&mut p, &bib);
        p.platine.unwrap()
    }

    /// Nur die Quader (Platte + eckige Teile)
    fn quader(pl: &Platine) -> Vec<Quader> {
        koerper(pl)
            .into_iter()
            .filter_map(|k| match k {
                Koerper::Quader(q) => Some(q),
                Koerper::Zylinder(_) => None,
            })
            .collect()
    }

    #[test]
    fn rund_und_loecher() {
        let pl = platine();
        let k = koerper(&pl);
        // LED (-P1) ist rund
        let led = k.iter().find_map(|k| match k {
            Koerper::Zylinder(z) if z.name == "-P1" => Some(z),
            _ => None,
        });
        assert!(led.is_some_and(|z| z.radius > 2.0 && z.z[0] == 1.6));
        // Platte hat ein Loch pro THT-Pad + Via
        let tht = crate::fertigung::pads(&pl)
            .iter()
            .filter(|p| p.bohrung > 0)
            .count();
        assert_eq!(quader(&pl)[0].loecher.len(), tht + pl.vias.len());
        assert!(tht > 0);
    }

    #[test]
    fn platte_und_bauteile() {
        let mut pl = platine();
        let q = quader(&pl);
        let runde = pl.teile.len() + 1 - q.len();
        assert_eq!(runde, 1);
        assert_eq!(q[0].max[2], 1.6);
        // Bauteile oben auf der Platte, alle mit Höhe aus dem Footprint
        for x in &q[1..] {
            assert_eq!(x.min[2], 1.6);
            assert!(x.max[2] > 1.6);
            assert!(x.min[0] < x.max[0] && x.min[1] < x.max[1]);
        }
        // Teil auf die Unterseite: Körper unter der Platte
        platzieren::seite_wechseln(&mut pl, 0);
        let u = &quader(&pl)[1];
        assert_ne!(u.name, "-P1");
        assert!(u.max[2] <= 0.0 && u.min[2] < 0.0);
        let t = platine_step(&pl, "LED");
        assert_eq!(
            t.matches("=MANIFOLD_SOLID_BREP(").count(),
            pl.teile.len() + 1
        );
    }

    #[test]
    fn drehen_tauscht_breite_und_tiefe() {
        let mut pl = platine();
        let i = platzieren::index_von(&pl, "-R1").unwrap();
        let k = |pl: &Platine| {
            let q = quader(pl).into_iter().find(|q| q.name == "-R1").unwrap();
            (q.max[0] - q.min[0], q.max[1] - q.min[1])
        };
        let (b, t) = k(&pl);
        platzieren::drehen(&mut pl, i);
        let (b2, t2) = k(&pl);
        assert!((b - t2).abs() < 1e-6 && (t - b2).abs() < 1e-6);
    }
}
