//! Geometrie für Kupfer in mm: Abstände zwischen Pads, Bahnen und Vias.

use ecad_core::Punkt;

/// Kupfer-Form.
pub(crate) enum Geo {
    /// Rechteck min/max
    Feld((f64, f64), (f64, f64)),
    /// Linienzug mit Breite
    Zug(Vec<(f64, f64)>, f64),
    /// Kreis Mitte + Radius
    Rund((f64, f64), f64),
}

pub(crate) fn mm(p: Punkt) -> (f64, f64) {
    (p.x.als_mm(), p.y.als_mm())
}

/// Abstand Punkt ↔ Strecke.
pub(crate) fn punkt_strecke(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    (qx * qx + qy * qy).sqrt()
}

/// Schneiden sich zwei Strecken?
fn schneiden(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let kreuz = |o: (f64, f64), p: (f64, f64), q: (f64, f64)| {
        (p.0 - o.0) * (q.1 - o.1) - (p.1 - o.1) * (q.0 - o.0)
    };
    let (d1, d2) = (kreuz(c, d, a), kreuz(c, d, b));
    let (d3, d4) = (kreuz(a, b, c), kreuz(a, b, d));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// Abstand Strecke ↔ Strecke.
fn strecke_strecke(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> f64 {
    if schneiden(a, b, c, d) {
        return 0.0;
    }
    [
        punkt_strecke(a, c, d),
        punkt_strecke(b, c, d),
        punkt_strecke(c, a, b),
        punkt_strecke(d, a, b),
    ]
    .into_iter()
    .fold(f64::MAX, f64::min)
}

/// Abstand Strecke ↔ Rechteck (0 = berührt oder drin).
fn strecke_feld(a: (f64, f64), b: (f64, f64), min: (f64, f64), max: (f64, f64)) -> f64 {
    let drin = |p: (f64, f64)| p.0 >= min.0 && p.0 <= max.0 && p.1 >= min.1 && p.1 <= max.1;
    if drin(a) || drin(b) {
        return 0.0;
    }
    let ecken = [min, (max.0, min.1), max, (min.0, max.1)];
    (0..4)
        .map(|i| strecke_strecke(a, b, ecken[i], ecken[(i + 1) % 4]))
        .fold(f64::MAX, f64::min)
}

/// Strecke von Punkt zu Punkt in mm.
type Strecke = ((f64, f64), (f64, f64));

/// Strecken eines Elements (Punkt = Strecke der Länge 0) und halbe Breite.
fn als_strecken(g: &Geo) -> (Vec<Strecke>, f64) {
    match g {
        Geo::Zug(p, b) => (p.windows(2).map(|w| (w[0], w[1])).collect(), b / 2.0),
        Geo::Rund(m, r) => (vec![(*m, *m)], *r),
        Geo::Feld(..) => (Vec::new(), 0.0),
    }
}

/// Abstand Kante zu Kante in mm (0 oder kleiner = berühren sich).
pub(crate) fn abstand(x: &Geo, y: &Geo) -> f64 {
    match (x, y) {
        (Geo::Feld(a0, a1), Geo::Feld(b0, b1)) => {
            let dx = (b0.0 - a1.0).max(a0.0 - b1.0).max(0.0);
            let dy = (b0.1 - a1.1).max(a0.1 - b1.1).max(0.0);
            (dx * dx + dy * dy).sqrt()
        }
        (Geo::Feld(min, max), andere) | (andere, Geo::Feld(min, max)) => {
            let (s, r) = als_strecken(andere);
            s.iter()
                .map(|(a, b)| strecke_feld(*a, *b, *min, *max) - r)
                .fold(f64::MAX, f64::min)
        }
        _ => {
            let (s1, r1) = als_strecken(x);
            let (s2, r2) = als_strecken(y);
            let mut best = f64::MAX;
            for (a, b) in &s1 {
                for (c, d) in &s2 {
                    best = best.min(strecke_strecke(*a, *b, *c, *d) - r1 - r2);
                }
            }
            best
        }
    }
}

/// Berühren sich zwei Formen?
pub(crate) fn beruehren(x: &Geo, y: &Geo) -> bool {
    abstand(x, y) <= 0.0
}

/// Ein paar typische Punkte einer Form (für die Fehler-Markierung).
fn kernpunkte(g: &Geo) -> Vec<(f64, f64)> {
    match g {
        Geo::Feld(a, b) => vec![
            ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
            *a,
            *b,
            (a.0, b.1),
            (b.0, a.1),
        ],
        Geo::Rund(m, _) => vec![*m],
        Geo::Zug(p, _) => {
            let mut v = p.clone();
            for w in p.windows(2) {
                for i in 1..8 {
                    let t = i as f64 / 8.0;
                    v.push((
                        w[0].0 + t * (w[1].0 - w[0].0),
                        w[0].1 + t * (w[1].1 - w[0].1),
                    ));
                }
            }
            v
        }
    }
}

/// Ungefährer Ort, an dem sich zwei Formen am nächsten sind.
pub(crate) fn naechster_ort(x: &Geo, y: &Geo) -> Punkt {
    let (kx, ky) = (kernpunkte(x), kernpunkte(y));
    let mut best = (f64::MAX, (0.0, 0.0));
    for a in &kx {
        for b in &ky {
            let d = (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
            if d < best.0 {
                best = (d, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
            }
        }
    }
    Punkt::mm_f(best.1.0, best.1.1)
}

/// Abstand einer Form zum Rand eines Rechtecks (innen gemessen, negativ = ragt hinaus).
pub(crate) fn abstand_zum_rand(g: &Geo, min: (f64, f64), max: (f64, f64)) -> f64 {
    let innen = |p: (f64, f64)| {
        (p.0 - min.0)
            .min(max.0 - p.0)
            .min(p.1 - min.1)
            .min(max.1 - p.1)
    };
    match g {
        Geo::Feld(a, b) => [*a, *b].into_iter().map(innen).fold(f64::MAX, f64::min),
        Geo::Rund(m, r) => innen(*m) - r,
        Geo::Zug(p, b) => p.iter().map(|q| innen(*q)).fold(f64::MAX, f64::min) - b / 2.0,
    }
}

/// Kasten um eine Form (min, max).
pub(crate) type Kasten = ((f64, f64), (f64, f64));

/// Kleinster Kasten, in den die Form samt Breite passt.
pub(crate) fn kasten(g: &Geo) -> Kasten {
    let um = |p: &[(f64, f64)], r: f64| {
        let leer = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        p.iter().fold(leer, |(min, max), q| {
            (
                (min.0.min(q.0 - r), min.1.min(q.1 - r)),
                (max.0.max(q.0 + r), max.1.max(q.1 + r)),
            )
        })
    };
    match g {
        Geo::Feld(a, b) => (*a, *b),
        Geo::Rund(m, r) => um(&[*m], *r),
        Geo::Zug(p, b) => um(p, b / 2.0),
    }
}

/// Paare (i < j), deren Kästen höchstens `rand` mm auseinander liegen, sortiert.
/// Nur diese Paare muss man genau messen: alle anderen sind weiter weg.
///
/// ```text
///   ┌─1─┐ ┌─2─┐              1–2 nah: messen
///   └───┘ └───┘      ┌─3─┐   3 weit weg: überspringen
///                    └───┘
/// ```
pub(crate) fn nahe_paare(kaesten: &[Kasten], rand: f64) -> Vec<(usize, usize)> {
    // Kleine Zugabe, damit Rundungsfehler nie ein Paar verschlucken
    let rand = rand + 1e-6;
    let mut nach_x: Vec<usize> = (0..kaesten.len()).collect();
    nach_x.sort_by(|a, b| kaesten[*a].0.0.total_cmp(&kaesten[*b].0.0));
    let mut paare = Vec::new();
    for (n, &i) in nach_x.iter().enumerate() {
        let (min, max) = kaesten[i];
        for &j in &nach_x[n + 1..] {
            let (cmin, cmax) = kaesten[j];
            if cmin.0 > max.0 + rand {
                break; // alle weiteren liegen noch weiter rechts
            }
            if cmin.1 <= max.1 + rand && min.1 <= cmax.1 + rand {
                paare.push((i.min(j), i.max(j)));
            }
        }
    }
    paare.sort_unstable();
    paare
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nahe_paare_findet_alle_beruehrungen() {
        // Pseudo-Zufall, immer gleich: Felder, Kreise und Bahnen gemischt
        let mut z = 7_u64;
        let mut zahl = |bis: f64| {
            z = z
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (z >> 40) as f64 / (1 << 24) as f64 * bis
        };
        let formen: Vec<Geo> = (0..150)
            .map(|i| {
                let p = (zahl(60.0), zahl(60.0));
                let q = (p.0 + zahl(9.0) - 3.0, p.1 + zahl(9.0) - 3.0);
                match i % 3 {
                    0 => Geo::Feld(p, (p.0 + zahl(4.0), p.1 + zahl(4.0))),
                    1 => Geo::Rund(p, zahl(2.0)),
                    _ => Geo::Zug(vec![p, q, (q.0, p.1)], zahl(1.0)),
                }
            })
            .collect();
        let kaesten: Vec<Kasten> = formen.iter().map(kasten).collect();
        for rand in [0.0, 0.2, 5.0] {
            let nah = |i: usize, j: usize| abstand(&formen[i], &formen[j]) <= rand;
            let mut einzeln = Vec::new();
            for i in 0..formen.len() {
                einzeln.extend((i + 1..formen.len()).filter(|j| nah(i, *j)).map(|j| (i, j)));
            }
            let mut schnell = nahe_paare(&kaesten, rand);
            assert!(schnell.len() < 150 * 149 / 4, "{}", schnell.len());
            schnell.retain(|(i, j)| nah(*i, *j));
            assert!(!schnell.is_empty());
            assert_eq!(schnell, einzeln);
        }
    }
}
