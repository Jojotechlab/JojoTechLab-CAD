//! Hutschienen und Kabelkanäle auf der Montageplatte ändern.
//!
//! ```text
//!   Griff:  ├──────── Hutschiene ────────┤     Mitte = verschieben
//!         Links                        Rechts  Enden = länger / kürzer
//! ```
//! Geräte auf einer Schiene fahren mit, wenn die Schiene verschoben wird.

use ecad_core::aufbau::{Hutschiene, Kanal, Montageplatte, SCHIENE_HOEHE};
use ecad_core::{Laenge, Punkt};

/// Raster in mm.
const RASTER: f64 = 5.0;
/// Kürzeste Schiene und kleinster Kanal in mm.
const MINDEST: f64 = 20.0;

/// Hutschiene oder Kanal (Nummer in der Liste der Platte).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Teil {
    Schiene(usize),
    Kanal(usize),
}

/// Wo wird angefasst? Ein Rand (−1 / +1) je Richtung, 0 = nicht dieser Rand.
/// Beide 0 = ganzes Teil verschieben.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Griff {
    pub x: i8,
    pub y: i8,
}

impl Griff {
    pub const GANZ: Griff = Griff { x: 0, y: 0 };
}

/// Lage eines Teils in mm: (links, oben, rechts, unten).
pub fn rechteck(p: &Montageplatte, teil: Teil) -> Option<(f64, f64, f64, f64)> {
    match teil {
        Teil::Schiene(i) => p.schienen.get(i).map(Hutschiene::rechteck_mm),
        Teil::Kanal(i) => p.kanaele.get(i).map(Kanal::rechteck_mm),
    }
}

/// Teil unter dem Punkt (mm). Schienen gehen vor. `rand` = Greifbreite der Ränder in mm.
pub fn treffer(p: &Montageplatte, x: f64, y: f64, rand: f64) -> Option<(Teil, Griff)> {
    let schienen = (0..p.schienen.len()).rev().map(Teil::Schiene);
    let kanaele = (0..p.kanaele.len()).rev().map(Teil::Kanal);
    schienen.chain(kanaele).find_map(|t| {
        let (l, o, r, u) = rechteck(p, t)?;
        if !(l..=r).contains(&x) || !(o..=u).contains(&y) {
            return None;
        }
        let seite = |a: f64, b: f64, w: f64| {
            // Schmale Teile: in der Mitte bleibt immer Platz zum Verschieben
            let g = rand.min((b - a) / 4.0);
            i8::from(w > b - g) - i8::from(w < a + g)
        };
        let griff = Griff {
            x: seite(l, r, x),
            y: match t {
                Teil::Schiene(_) => 0,
                Teil::Kanal(_) => seite(o, u, y),
            },
        };
        Some((t, griff))
    })
}

fn rasten(w: f64) -> f64 {
    (w / RASTER).round() * RASTER
}

/// Bereich a..b in eine Richtung ändern, immer auf der Platte (0..=ende).
fn strecke(a: f64, b: f64, rand: i8, d: f64, ende: f64) -> (f64, f64) {
    let mindest = MINDEST.min(ende);
    match rand {
        0 => {
            let n = rasten(a + d).clamp(0.0, (ende - (b - a)).max(0.0));
            (n, n + (b - a))
        }
        r if r < 0 => (rasten(a + d).min(b - mindest).max(0.0), b),
        _ => (a, rasten(b + d).max(a + mindest).min(ende)),
    }
}

/// Teil um (dx, dy) mm ziehen. `vorher` = Platte beim Anfassen: So bleibt das
/// Ergebnis gleich, egal wie viele kleine Schritte die Maus macht.
pub fn ziehen(
    p: &mut Montageplatte,
    vorher: &Montageplatte,
    teil: Teil,
    griff: Griff,
    d: (f64, f64),
) {
    p.clone_from(vorher);
    let Some((l, o, r, u)) = rechteck(vorher, teil) else {
        return;
    };
    let (breite, hoehe) = (p.breite.als_mm(), p.hoehe.als_mm());
    // Beim Ziehen am Rand bleibt die andere Richtung stehen
    let (dx, dy) = match (griff.x, griff.y) {
        (0, 0) => d,
        (0, _) => (0.0, d.1),
        (_, 0) => (d.0, 0.0),
        _ => d,
    };
    let (l2, r2) = if dx == 0.0 {
        (l, r)
    } else {
        strecke(l, r, griff.x, dx, breite)
    };
    match teil {
        Teil::Schiene(i) => {
            let halb = SCHIENE_HOEHE.als_mm() / 2.0;
            let alt = vorher.schienen[i];
            let mut neu = Hutschiene {
                y: alt.y,
                von: Laenge::mm_f(l2),
                bis: Laenge::mm_f(r2),
            };
            if griff == Griff::GANZ && dy != 0.0 {
                let y = rasten(alt.y.als_mm() + dy).clamp(halb, (hoehe - halb).max(halb));
                neu.y = Laenge::mm_f(y);
            }
            // Geräte fahren nur mit, wenn die ganze Schiene wandert
            if griff == Griff::GANZ {
                let weg = Punkt::neu(neu.von - alt.von, neu.y - alt.y);
                for (e, war) in p.geraete.iter_mut().zip(&vorher.geraete) {
                    if vorher.schiene_von(war) == Some(i) {
                        e.position = war.position + weg;
                    }
                }
            }
            p.schienen[i] = neu;
        }
        Teil::Kanal(i) => {
            let (o2, u2) = if dy == 0.0 {
                (o, u)
            } else {
                strecke(o, u, griff.y, dy, hoehe)
            };
            p.kanaele[i] = Kanal {
                a: Punkt::mm_f(l2, o2),
                b: Punkt::mm_f(r2, u2),
            };
        }
    }
}

/// Neue Hutschiene in der größten Lücke (von oben nach unten) anlegen.
pub fn schiene_anlegen(p: &mut Montageplatte) -> Teil {
    let (b, h) = (p.breite.als_mm(), p.hoehe.als_mm());
    let mut y: Vec<f64> = p.schienen.iter().map(|s| s.y.als_mm()).collect();
    y.extend([0.0, h]);
    y.sort_by(f64::total_cmp);
    let luecke = y
        .windows(2)
        .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
    let mitte = luecke.map_or(h / 2.0, |w| rasten((w[0] + w[1]) / 2.0));
    // Gleiche Länge wie die anderen Schienen
    let (von, bis) = p.schienen.first().map_or(
        (
            Laenge::mm_f(rasten(b * 0.15)),
            Laenge::mm_f(rasten(b * 0.85)),
        ),
        |s| (s.von, s.bis),
    );
    p.schienen.push(Hutschiene {
        y: Laenge::mm_f(mitte),
        von,
        bis,
    });
    Teil::Schiene(p.schienen.len() - 1)
}

/// Neuer waagerechter Kabelkanal (40 mm hoch) in der Mitte der Platte.
pub fn kanal_anlegen(p: &mut Montageplatte) -> Teil {
    let (b, h) = (p.breite.als_mm(), p.hoehe.als_mm());
    let y = rasten(h / 2.0);
    p.kanaele.push(Kanal {
        a: Punkt::mm_f(20.0, y - 20.0),
        b: Punkt::mm_f(b - 20.0, y + 20.0),
    });
    Teil::Kanal(p.kanaele.len() - 1)
}

/// Schiene oder Kanal löschen. Geräte bleiben auf der Platte liegen.
pub fn loeschen(p: &mut Montageplatte, teil: Teil) -> bool {
    match teil {
        Teil::Schiene(i) if i < p.schienen.len() => drop(p.schienen.remove(i)),
        Teil::Kanal(i) if i < p.kanaele.len() => drop(p.kanaele.remove(i)),
        _ => return false,
    }
    true
}

/// Maße von Hand setzen (mm). Bei einer Schiene zählt nur x, die Höhe ist genormt.
pub fn masse_setzen(p: &mut Montageplatte, teil: Teil, (l, o, r, u): (f64, f64, f64, f64)) {
    let vorher = p.clone();
    let Some(alt) = rechteck(&vorher, teil) else {
        return;
    };
    match teil {
        Teil::Schiene(i) => {
            ziehen(p, &vorher, teil, Griff::GANZ, (0.0, o - alt.1));
            // Genau der eingegebene Wert, ohne Raster
            let dy = Laenge::mm_f(o - alt.1) - (p.schienen[i].y - vorher.schienen[i].y);
            p.schienen[i].y = p.schienen[i].y + dy;
            for (e, war) in p.geraete.iter_mut().zip(&vorher.geraete) {
                if vorher.schiene_von(war) == Some(i) {
                    e.position.y = e.position.y + dy;
                }
            }
            p.schienen[i].von = Laenge::mm_f(l.min(r));
            p.schienen[i].bis = Laenge::mm_f(r.max(l));
        }
        Teil::Kanal(i) => {
            p.kanaele[i] = Kanal {
                a: Punkt::mm_f(l, o),
                b: Punkt::mm_f(r, u),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aufbau;
    use ecad_core::aufbau::Einbau;

    fn platte() -> Montageplatte {
        let mut p = aufbau::standard_platte("P", 600, 800);
        // Gerät mittig auf Schiene 0 (y = 155)
        p.geraete.push(Einbau {
            kennzeichen: "-Q1".into(),
            position: Punkt::mm(100, 115),
            breite: Laenge::mm(45),
            hoehe: Laenge::mm(80),
        });
        p
    }

    #[test]
    fn schiene_nimmt_geraete_mit() {
        let vorher = platte();
        assert_eq!(vorher.schiene_von(&vorher.geraete[0]), Some(0));
        let mut p = vorher.clone();
        ziehen(&mut p, &vorher, Teil::Schiene(0), Griff::GANZ, (0.0, 21.0));
        assert_eq!(p.schienen[0].y, Laenge::mm(175));
        assert_eq!(p.geraete[0].position, Punkt::mm(100, 135));
        assert_eq!(p.schiene_von(&p.geraete[0]), Some(0));
        // Am Ende ziehen: nur länger, Geräte bleiben
        let rechts = Griff { x: 1, y: 0 };
        ziehen(&mut p, &vorher, Teil::Schiene(0), rechts, (-100.0, 50.0));
        assert_eq!(p.schienen[0].bis, vorher.schienen[0].bis - Laenge::mm(100));
        assert_eq!(p.geraete, vorher.geraete);
    }

    #[test]
    fn nichts_verlaesst_die_platte() {
        let vorher = platte();
        let mut p = vorher.clone();
        for t in [Teil::Schiene(0), Teil::Kanal(0)] {
            for x in -1..=1 {
                for y in -1..=1 {
                    for d in [(-5000.0, -5000.0), (5000.0, 5000.0)] {
                        ziehen(&mut p, &vorher, t, Griff { x, y }, d);
                        let (l, o, r, u) = rechteck(&p, t).unwrap();
                        assert!(l >= 0.0 && o >= 0.0 && r <= 600.0 && u <= 800.0);
                        assert!(r - l >= MINDEST && u - o >= MINDEST);
                    }
                }
            }
        }
    }

    #[test]
    fn anfassen_anlegen_loeschen() {
        let mut p = platte();
        let y = p.schienen[0].y.als_mm();
        assert_eq!(
            treffer(&p, 300.0, y, 10.0),
            Some((Teil::Schiene(0), Griff::GANZ))
        );
        let (_, g) = treffer(&p, 92.0, y, 10.0).unwrap();
        assert_eq!(g, Griff { x: -1, y: 0 });
        let (k, s) = (p.kanaele.len(), p.schienen.len());
        assert_eq!(schiene_anlegen(&mut p), Teil::Schiene(s));
        assert_eq!(kanal_anlegen(&mut p), Teil::Kanal(k));
        assert!(loeschen(&mut p, Teil::Kanal(k)) && !loeschen(&mut p, Teil::Kanal(k)));
        assert_eq!(p.geraete.len(), 1);
    }

    #[test]
    fn genaue_masse() {
        let mut p = platte();
        masse_setzen(&mut p, Teil::Schiene(0), (93.0, 140.5, 400.0, 0.0));
        assert_eq!(p.schienen[0].von, Laenge::mm(93));
        assert_eq!(p.schienen[0].y, Laenge::mm(158));
        assert_eq!(p.geraete[0].position, Punkt::mm(100, 118));
    }
}
