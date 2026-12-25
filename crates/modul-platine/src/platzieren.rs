//! Platzieren: Teile auf der Platine verschieben, drehen, auf die Unterseite.
//!
//! Alle Funktionen arbeiten nur auf der `Platine` (kein GUI).
//! Prüfung `platzierung_pruefen`: Teil außerhalb der Platine,
//! Sperrflächen (Courtyards) überlappen. Das ist die Vorstufe zum DRC (P5).

use ecad_core::{Footprint, Laenge, Platine, PlatinenTeil, Punkt};

use crate::uebernahme::Platzierer;

/// Sperrfläche eines Teils auf der Platine (Lage angewendet, min/max).
pub fn sperrflaeche(teil: &PlatinenTeil, fp: &Footprint) -> (Punkt, Punkt) {
    let (a, b) = fp.courtyard;
    let (p, q) = (teil.lage.anwenden(a), teil.lage.anwenden(b));
    (
        Punkt::neu(p.x.min(q.x), p.y.min(q.y)),
        Punkt::neu(p.x.max(q.x), p.y.max(q.y)),
    )
}

/// Teil unter dem Punkt (oberstes zuerst: Oberseite vor Unterseite).
pub fn teil_bei(platine: &Platine, p: Punkt) -> Option<usize> {
    let drin = |i: &usize| {
        let t = &platine.teile[*i];
        platine.footprint_von(t).is_some_and(|fp| {
            let (a, b) = sperrflaeche(t, fp);
            p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y
        })
    };
    let alle = 0..platine.teile.len();
    let oben = alle
        .clone()
        .rev()
        .find(|i| !platine.teile[*i].unten && drin(i));
    oben.or_else(|| alle.rev().find(|i| platine.teile[*i].unten && drin(i)))
}

/// Teil nach Kennzeichen (Index).
pub fn index_von(platine: &Platine, kennzeichen: &str) -> Option<usize> {
    platine
        .teile
        .iter()
        .position(|t| t.kennzeichen == kennzeichen)
}

/// Teil auf eine Position setzen (Mitte), auf das Raster gerundet.
pub fn verschieben(platine: &mut Platine, i: usize, ziel: Punkt, raster: Laenge) {
    if let Some(t) = platine.teile.get_mut(i) {
        t.lage.position = if raster.0 > 0 {
            ziel.auf_raster(raster)
        } else {
            ziel
        };
    }
}

/// Um 90° drehen (gegen den Uhrzeigersinn).
pub fn drehen(platine: &mut Platine, i: usize) {
    if let Some(t) = platine.teile.get_mut(i) {
        t.lage.drehung = t.lage.drehung.weiter();
    }
}

/// Auf die andere Seite der Platine (gespiegelt, wie von unten gesehen).
pub fn seite_wechseln(platine: &mut Platine, i: usize) {
    if let Some(t) = platine.teile.get_mut(i) {
        t.unten = !t.unten;
        t.lage.gespiegelt = t.unten;
    }
}

/// Alle Teile neu in Reihen auf die Platine legen (Reihenfolge wie im Plan).
pub fn alle_anordnen(platine: &mut Platine) {
    let mut platz = Platzierer::neu(platine, false);
    for i in 0..platine.teile.len() {
        let fp = platine.footprint_von(&platine.teile[i]).cloned();
        if let Some(fp) = fp {
            let t = &mut platine.teile[i];
            // Drehung und Seite zurücksetzen: sonst passt die Reihe nicht
            t.lage = platz.naechste(&fp);
            t.lage.gespiegelt = t.unten;
        }
    }
}

/// Problem bei der Platzierung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Platzfehler {
    /// Teil ragt aus der Platine heraus
    Ausserhalb(String),
    /// Sperrflächen zweier Teile auf derselben Seite überlappen
    Ueberlappung(String, String),
}

impl std::fmt::Display for Platzfehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Platzfehler::Ausserhalb(k) => write!(f, "{k} liegt (teilweise) außerhalb der Platine"),
            Platzfehler::Ueberlappung(a, b) => write!(f, "{a} und {b} überlappen"),
        }
    }
}

/// Platzierung prüfen. Leere Liste = in Ordnung.
pub fn platzierung_pruefen(platine: &Platine) -> Vec<Platzfehler> {
    let (u0, u1) = platine.umriss;
    let flaechen: Vec<(usize, (Punkt, Punkt))> = platine
        .teile
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((i, sperrflaeche(t, platine.footprint_von(t)?))))
        .collect();
    let mut fehler = Vec::new();
    for (i, (a, b)) in &flaechen {
        if a.x < u0.x || a.y < u0.y || b.x > u1.x || b.y > u1.y {
            fehler.push(Platzfehler::Ausserhalb(
                platine.teile[*i].kennzeichen.clone(),
            ));
        }
    }
    for (n, (i, (a, b))) in flaechen.iter().enumerate() {
        for (j, (c, d)) in &flaechen[n + 1..] {
            let (ti, tj) = (&platine.teile[*i], &platine.teile[*j]);
            // Echte Überlappung (Berühren ist erlaubt), nur auf derselben Seite
            let ueber = a.x < d.x && c.x < b.x && a.y < d.y && c.y < b.y;
            if ueber && ti.unten == tj.unten {
                fehler.push(Platzfehler::Ueberlappung(
                    ti.kennzeichen.clone(),
                    tj.kennzeichen.clone(),
                ));
            }
        }
    }
    fehler
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grundfootprints;
    use ecad_core::{Drehung, Lage};

    /// Platine 50 × 40 mm mit zwei Widerständen nebeneinander.
    fn platine() -> Platine {
        let fp = grundfootprints()
            .into_iter()
            .find(|f| f.name == "R-axial-RM10.16")
            .unwrap();
        let teil = |k: &str, x: i64| PlatinenTeil {
            kennzeichen: k.into(),
            footprint: fp.name.clone(),
            lage: Lage::bei(Punkt::mm(x, 20)),
            unten: false,
            netze: Default::default(),
        };
        let mut p = Platine {
            umriss: (Punkt::mm(0, 0), Punkt::mm(50, 40)),
            ..Platine::default()
        };
        p.teile = vec![teil("-R1", 10), teil("-R2", 30)];
        p.footprints.insert(fp.name.clone(), fp);
        p
    }

    #[test]
    fn treffer_und_verschieben_mit_raster() {
        let mut p = platine();
        assert_eq!(teil_bei(&p, Punkt::mm(10, 20)), Some(0));
        assert_eq!(teil_bei(&p, Punkt::mm(20, 35)), None);
        verschieben(&mut p, 1, Punkt::mm_f(30.3, 25.9), Laenge::mm_f(0.5));
        assert_eq!(p.teile[1].lage.position, Punkt::mm_f(30.5, 26.0));
        assert!(platzierung_pruefen(&p).is_empty());
    }

    #[test]
    fn ueberlappung_und_ausserhalb() {
        let mut p = platine();
        verschieben(&mut p, 1, Punkt::mm(12, 20), Laenge::NULL);
        assert_eq!(
            platzierung_pruefen(&p),
            vec![Platzfehler::Ueberlappung("-R1".into(), "-R2".into())]
        );
        // Auf der Unterseite ist Überlappung erlaubt
        seite_wechseln(&mut p, 1);
        assert!(p.teile[1].lage.gespiegelt);
        assert!(platzierung_pruefen(&p).is_empty());
        verschieben(&mut p, 0, Punkt::mm(2, 20), Laenge::NULL);
        assert_eq!(
            platzierung_pruefen(&p),
            vec![Platzfehler::Ausserhalb("-R1".into())]
        );
    }

    #[test]
    fn drehen_aendert_sperrflaeche() {
        let mut p = platine();
        let fp = p.footprints["R-axial-RM10.16"].clone();
        let (a, b) = sperrflaeche(&p.teile[0], &fp);
        drehen(&mut p, 0);
        assert_eq!(p.teile[0].lage.drehung, Drehung::Grad90);
        let (c, d) = sperrflaeche(&p.teile[0], &fp);
        // Breite und Höhe sind getauscht
        assert_eq!((b.x - a.x), (d.y - c.y));
    }

    #[test]
    fn anordnen_legt_alles_auf_die_platine() {
        let mut p = platine();
        verschieben(&mut p, 0, Punkt::mm(200, 200), Laenge::NULL);
        drehen(&mut p, 0);
        alle_anordnen(&mut p);
        assert!(platzierung_pruefen(&p).is_empty());
        assert_eq!(p.teile[0].lage.drehung, Drehung::Grad0);
        assert_eq!(index_von(&p, "-R2"), Some(1));
    }
}
