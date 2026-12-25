//! Routen: Leiterbahnen und Vias setzen, finden, löschen.

use ecad_core::{Kupferlage, Laenge, Leiterbahn, Platine, Punkt, Via};

fn mm(p: Punkt) -> (f64, f64) {
    (p.x.als_mm(), p.y.als_mm())
}

/// Abstand Punkt ↔ Strecke in mm.
fn abstand(p: Punkt, a: Punkt, b: Punkt) -> f64 {
    let (p, a, b) = (mm(p), mm(a), mm(b));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    ((a.0 + t * dx - p.0).powi(2) + (a.1 + t * dy - p.1).powi(2)).sqrt()
}

/// Leiterbahn unter dem Punkt (Toleranz in mm zusätzlich zur halben Breite).
pub fn bahn_bei(platine: &Platine, p: Punkt, toleranz: f64) -> Option<usize> {
    platine.bahnen.iter().rposition(|b| {
        let r = b.breite.als_mm() / 2.0 + toleranz;
        b.strecken().any(|(a, c)| abstand(p, a, c) <= r)
    })
}

/// Via unter dem Punkt.
pub fn via_bei(platine: &Platine, p: Punkt, toleranz: f64) -> Option<usize> {
    platine.vias.iter().rposition(|v| {
        abstand(p, v.position, v.position) <= v.durchmesser.als_mm() / 2.0 + toleranz
    })
}

/// Pad unter dem Punkt auf dieser Lage: (Netz, Mitte des Pads).
fn pad_bei(platine: &Platine, p: Punkt, lage: Kupferlage) -> Option<(String, Punkt)> {
    for t in &platine.teile {
        let Some(fp) = platine.footprint_von(t) else {
            continue;
        };
        for pad in &fp.pads {
            let seite = if t.unten {
                Kupferlage::Unten
            } else {
                Kupferlage::Oben
            };
            if pad.art.ist_smd() && seite != lage {
                continue;
            }
            let (a, b) = pad.grenzen();
            let (a, b) = (t.lage.anwenden(a), t.lage.anwenden(b));
            let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
            let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
            if p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1 {
                let netz = t.netze.get(&pad.nummer).cloned().unwrap_or_default();
                return Some((netz, t.lage.anwenden(pad.position)));
            }
        }
    }
    None
}

/// Wo eine Leiterbahn anfangen oder enden kann: Pad, Via oder Bahn
/// auf dieser Lage. Ergebnis: (Netz, Punkt zum Einrasten).
pub fn anschluss_bei(platine: &Platine, p: Punkt, lage: Kupferlage) -> Option<(String, Punkt)> {
    if let Some(x) = pad_bei(platine, p, lage) {
        return Some(x);
    }
    if let Some(i) = via_bei(platine, p, 0.1) {
        let v = &platine.vias[i];
        return Some((v.netz.clone(), v.position));
    }
    let i = platine
        .bahnen
        .iter()
        .rposition(|b| b.lage == lage && bahn_bei_einzeln(b, p))?;
    Some((platine.bahnen[i].netz.clone(), p))
}

fn bahn_bei_einzeln(b: &Leiterbahn, p: Punkt) -> bool {
    let r = b.breite.als_mm() / 2.0 + 0.1;
    b.strecken().any(|(a, c)| abstand(p, a, c) <= r)
}

/// Leiterbahn speichern. Doppelte Punkte fallen weg. `false` = zu kurz.
pub fn bahn_setzen(platine: &mut Platine, netz: &str, lage: Kupferlage, punkte: &[Punkt]) -> bool {
    let mut p: Vec<Punkt> = Vec::new();
    for q in punkte {
        if p.last() != Some(q) {
            p.push(*q);
        }
    }
    if p.len() < 2 {
        return false;
    }
    let breite = platine.regeln.breite_fuer(netz);
    platine.bahnen.push(Leiterbahn {
        netz: netz.to_string(),
        lage,
        breite,
        punkte: p,
    });
    true
}

/// Via mit den Standard-Maßen setzen.
pub fn via_setzen(platine: &mut Platine, netz: &str, position: Punkt) {
    platine.vias.push(Via {
        netz: netz.to_string(),
        position,
        durchmesser: platine.regeln.via_durchmesser,
        bohrung: platine.regeln.via_bohrung,
    });
}

/// Breite eines Netzes ändern: Regel speichern und vorhandene Bahnen anpassen.
pub fn netzbreite_setzen(platine: &mut Platine, netz: &str, breite: Laenge) {
    if breite == platine.regeln.bahnbreite {
        platine.regeln.breiten.remove(netz);
    } else {
        platine.regeln.breiten.insert(netz.to_string(), breite);
    }
    for b in platine.bahnen.iter_mut().filter(|b| b.netz == netz) {
        b.breite = breite;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setzen_finden_breite() {
        let mut p = Platine::default();
        let punkte = [Punkt::mm(0, 0), Punkt::mm(0, 0), Punkt::mm(10, 0)];
        assert!(bahn_setzen(&mut p, "A", Kupferlage::Oben, &punkte));
        assert_eq!(p.bahnen[0].punkte.len(), 2);
        assert!(!bahn_setzen(
            &mut p,
            "A",
            Kupferlage::Oben,
            &[Punkt::mm(1, 1)]
        ));
        assert_eq!(bahn_bei(&p, Punkt::mm_f(5.0, 0.1), 0.0), Some(0));
        assert_eq!(bahn_bei(&p, Punkt::mm(5, 2), 0.0), None);
        let a = anschluss_bei(&p, Punkt::mm(5, 0), Kupferlage::Oben);
        assert_eq!(a.map(|x| x.0), Some("A".to_string()));
        assert!(anschluss_bei(&p, Punkt::mm(5, 0), Kupferlage::Unten).is_none());
        via_setzen(&mut p, "A", Punkt::mm(10, 0));
        assert_eq!(via_bei(&p, Punkt::mm_f(10.2, 0.0), 0.0), Some(0));
        netzbreite_setzen(&mut p, "A", Laenge::mm(1));
        assert_eq!(p.bahnen[0].breite, Laenge::mm(1));
        assert_eq!(p.regeln.breite_fuer("A"), Laenge::mm(1));
        netzbreite_setzen(&mut p, "A", Laenge::mm_f(0.25));
        assert!(p.regeln.breiten.is_empty());
    }
}
