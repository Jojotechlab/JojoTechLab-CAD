//! Grafik eines Symbols: Linien, Rechtecke, Kreise, Texte.
//!
//! Koordinaten sind relativ zum Symbol-Ursprung (wie die Pins).
//! Beim Zeichnen wird jede Form mit der `Lage` des Bauteils umgerechnet.

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Lage, Punkt};

/// Eine Grundform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum Form {
    /// Linienzug durch alle Punkte (mindestens 2).
    Linie { punkte: Vec<Punkt> },
    /// Rechteck zwischen zwei Ecken.
    Rechteck { a: Punkt, b: Punkt },
    /// Kreis.
    Kreis { mitte: Punkt, radius: Laenge },
    /// Text (Mitte), Höhe in nm.
    Text {
        position: Punkt,
        text: String,
        hoehe: Laenge,
    },
    /// Kreisbogen um `mitte`, von `start` gegen den Uhrzeigersinn (am Bildschirm)
    /// bis zur Richtung von `ende`. Radius = Abstand mitte–start.
    Bogen {
        mitte: Punkt,
        start: Punkt,
        ende: Punkt,
    },
    /// Gefülltes Vieleck (z. B. Dioden-Dreieck, Pfeilspitze). Wird geschlossen gezeichnet.
    Flaeche { punkte: Vec<Punkt> },
    /// Gefüllter Kreis (z. B. Verbindungspunkt).
    Scheibe { mitte: Punkt, radius: Laenge },
}

/// Feinheit, mit der Bögen als Linienzug gezeichnet werden (Punkte je Vollkreis).
pub const BOGEN_SCHRITTE: usize = 48;

impl Form {
    /// Linie aus Millimeter-Werten (praktisch für eingebaute Symbole).
    pub fn linie_mm(punkte: &[(f64, f64)]) -> Form {
        Form::Linie {
            punkte: punkte.iter().map(|&(x, y)| mm(x, y)).collect(),
        }
    }

    pub fn rechteck_mm(a: (f64, f64), b: (f64, f64)) -> Form {
        Form::Rechteck {
            a: mm(a.0, a.1),
            b: mm(b.0, b.1),
        }
    }

    pub fn kreis_mm(mitte: (f64, f64), radius: f64) -> Form {
        Form::Kreis {
            mitte: mm(mitte.0, mitte.1),
            radius: Laenge::mm_f(radius),
        }
    }

    /// Gefüllter Kreis.
    pub fn scheibe_mm(mitte: (f64, f64), radius: f64) -> Form {
        Form::Scheibe {
            mitte: mm(mitte.0, mitte.1),
            radius: Laenge::mm_f(radius),
        }
    }

    pub fn text_mm(position: (f64, f64), text: &str, hoehe: f64) -> Form {
        Form::Text {
            position: mm(position.0, position.1),
            text: text.into(),
            hoehe: Laenge::mm_f(hoehe),
        }
    }

    /// Form auf das Blatt umrechnen (Lage anwenden).
    pub fn platzieren(&self, lage: &Lage) -> Form {
        match self {
            Form::Linie { punkte } => Form::Linie {
                punkte: punkte.iter().map(|p| lage.anwenden(*p)).collect(),
            },
            Form::Rechteck { a, b } => {
                // Nach dem Drehen wieder als min/max-Ecken
                let (a, b) = (lage.anwenden(*a), lage.anwenden(*b));
                Form::Rechteck {
                    a: Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
                    b: Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
                }
            }
            Form::Kreis { mitte, radius } => Form::Kreis {
                mitte: lage.anwenden(*mitte),
                radius: *radius,
            },
            Form::Text {
                position,
                text,
                hoehe,
            } => Form::Text {
                position: lage.anwenden(*position),
                text: text.clone(),
                hoehe: *hoehe,
            },
            Form::Bogen { mitte, start, ende } => {
                // Spiegeln dreht die Laufrichtung um: Start und Ende tauschen
                let (s, e) = if lage.gespiegelt {
                    (ende, start)
                } else {
                    (start, ende)
                };
                Form::Bogen {
                    mitte: lage.anwenden(*mitte),
                    start: lage.anwenden(*s),
                    ende: lage.anwenden(*e),
                }
            }
            Form::Flaeche { punkte } => Form::Flaeche {
                punkte: punkte.iter().map(|p| lage.anwenden(*p)).collect(),
            },
            Form::Scheibe { mitte, radius } => Form::Scheibe {
                mitte: lage.anwenden(*mitte),
                radius: *radius,
            },
        }
    }

    /// Bogen aus Millimeter-Werten.
    pub fn bogen_mm(mitte: (f64, f64), start: (f64, f64), ende: (f64, f64)) -> Form {
        Form::Bogen {
            mitte: mm(mitte.0, mitte.1),
            start: mm(start.0, start.1),
            ende: mm(ende.0, ende.1),
        }
    }

    /// Gefülltes Vieleck aus Millimeter-Werten.
    pub fn flaeche_mm(punkte: &[(f64, f64)]) -> Form {
        Form::Flaeche {
            punkte: punkte.iter().map(|&(x, y)| mm(x, y)).collect(),
        }
    }

    /// Ist die Form gefüllt?
    pub fn ist_gefuellt(&self) -> bool {
        matches!(self, Form::Flaeche { .. } | Form::Scheibe { .. })
    }

    /// Füllung an/aus. Rechteck und Kreis werden zu Fläche/Scheibe und zurück.
    /// Linienzüge werden zur Fläche; eine Fläche wird ein geschlossener Linienzug.
    /// `None`, wenn es für die Form keine Füllung gibt (Text, Bogen).
    pub fn fuellung_umschalten(&self) -> Option<Form> {
        Some(match self {
            Form::Linie { punkte } if punkte.len() >= 3 => {
                let mut p = punkte.clone();
                // Geschlossener Zug: letzter = erster Punkt weglassen
                if p.first() == p.last() {
                    p.pop();
                }
                Form::Flaeche { punkte: p }
            }
            Form::Rechteck { a, b } => Form::Flaeche {
                punkte: vec![*a, Punkt::neu(b.x, a.y), *b, Punkt::neu(a.x, b.y)],
            },
            Form::Kreis { mitte, radius } => Form::Scheibe {
                mitte: *mitte,
                radius: *radius,
            },
            Form::Flaeche { punkte } => {
                let mut p = punkte.clone();
                p.extend(punkte.first().copied());
                Form::Linie { punkte: p }
            }
            Form::Scheibe { mitte, radius } => Form::Kreis {
                mitte: *mitte,
                radius: *radius,
            },
            _ => return None,
        })
    }

    /// Punkte entlang der Form (Bogen als Linienzug, Fläche geschlossen).
    /// Für Zeichnen, Anklicken und Grenzen. Kreis/Scheibe/Text: leer.
    pub fn umriss(&self) -> Vec<Punkt> {
        match self {
            Form::Linie { punkte } => punkte.clone(),
            Form::Rechteck { a, b } => {
                vec![*a, Punkt::neu(b.x, a.y), *b, Punkt::neu(a.x, b.y), *a]
            }
            Form::Flaeche { punkte } => {
                let mut p = punkte.clone();
                p.extend(punkte.first().copied());
                p
            }
            Form::Bogen { mitte, start, ende } => bogen_punkte(*mitte, *start, *ende),
            _ => Vec::new(),
        }
    }

    /// Umgebendes Rechteck (min, max).
    pub fn grenzen(&self) -> (Punkt, Punkt) {
        let aus = |ps: &mut dyn Iterator<Item = Punkt>| {
            let mut min = Punkt::neu(Laenge(i64::MAX), Laenge(i64::MAX));
            let mut max = Punkt::neu(Laenge(i64::MIN), Laenge(i64::MIN));
            for p in ps {
                min = Punkt::neu(min.x.min(p.x), min.y.min(p.y));
                max = Punkt::neu(max.x.max(p.x), max.y.max(p.y));
            }
            (min, max)
        };
        match self {
            Form::Linie { punkte } => aus(&mut punkte.iter().copied()),
            Form::Rechteck { a, b } => aus(&mut [*a, *b].into_iter()),
            Form::Kreis { mitte, radius } => {
                let r = Punkt::neu(*radius, *radius);
                (*mitte - r, *mitte + r)
            }
            Form::Text {
                position, hoehe, ..
            } => {
                let r = Punkt::neu(*hoehe, *hoehe);
                (*position - r, *position + r)
            }
            Form::Bogen { .. } => aus(&mut self.umriss().into_iter()),
            Form::Flaeche { punkte } => aus(&mut punkte.iter().copied()),
            Form::Scheibe { mitte, radius } => {
                let r = Punkt::neu(*radius, *radius);
                (*mitte - r, *mitte + r)
            }
        }
    }
}

/// Winkel eines Punkts um `mitte` in Bogenmaß, gegen den Uhrzeigersinn am Bildschirm
/// (Y zeigt nach unten, darum -dy).
fn winkel(mitte: Punkt, p: Punkt) -> f64 {
    let dx = (p.x.0 - mitte.x.0) as f64;
    let dy = (p.y.0 - mitte.y.0) as f64;
    (-dy).atan2(dx)
}

/// Bogen als Linienzug. Erster Punkt = `start`, letzter liegt in Richtung `ende`.
pub fn bogen_punkte(mitte: Punkt, start: Punkt, ende: Punkt) -> Vec<Punkt> {
    use std::f64::consts::TAU;
    let dx = (start.x.0 - mitte.x.0) as f64;
    let dy = (start.y.0 - mitte.y.0) as f64;
    let r = (dx * dx + dy * dy).sqrt();
    let a0 = winkel(mitte, start);
    let mut weite = (winkel(mitte, ende) - a0).rem_euclid(TAU);
    if weite < 1e-9 {
        weite = TAU; // Start = Ende: ganzer Kreis
    }
    let n = ((weite / TAU * BOGEN_SCHRITTE as f64).ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let t = a0 + weite * i as f64 / n as f64;
            Punkt::neu(
                Laenge(mitte.x.0 + (r * t.cos()).round() as i64),
                Laenge(mitte.y.0 - (r * t.sin()).round() as i64),
            )
        })
        .collect()
}

/// Bogen durch drei Punkte (Start, Zwischenpunkt, Ende), wie in KiCad.
/// Gibt (Mitte, Start, Ende) gegen den Uhrzeigersinn zurück. `None`, wenn die Punkte auf einer Geraden liegen.
pub fn bogen_aus_drei_punkten(a: Punkt, m: Punkt, e: Punkt) -> Option<(Punkt, Punkt, Punkt)> {
    let (ax, ay) = (a.x.0 as f64, a.y.0 as f64);
    let (bx, by) = (m.x.0 as f64, m.y.0 as f64);
    let (cx, cy) = (e.x.0 as f64, e.y.0 as f64);
    let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    if d.abs() < 1.0 {
        return None;
    }
    let q = |x: f64, y: f64| x * x + y * y;
    let ux = (q(ax, ay) * (by - cy) + q(bx, by) * (cy - ay) + q(cx, cy) * (ay - by)) / d;
    let uy = (q(ax, ay) * (cx - bx) + q(bx, by) * (ax - cx) + q(cx, cy) * (bx - ax)) / d;
    let mitte = Punkt::neu(Laenge(ux.round() as i64), Laenge(uy.round() as i64));
    // Liegt der Zwischenpunkt auf dem Weg gegen den Uhrzeigersinn von a nach e?
    use std::f64::consts::TAU;
    let a0 = winkel(mitte, a);
    let bis_m = (winkel(mitte, m) - a0).rem_euclid(TAU);
    let bis_e = (winkel(mitte, e) - a0).rem_euclid(TAU);
    Some(if bis_m <= bis_e {
        (mitte, a, e)
    } else {
        (mitte, e, a)
    })
}

fn mm(x: f64, y: f64) -> Punkt {
    Punkt::neu(Laenge::mm_f(x), Laenge::mm_f(y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometrie::Drehung;

    #[test]
    fn rechteck_bleibt_nach_drehung_geordnet() {
        let r = Form::rechteck_mm((-3.0, -2.0), (3.0, 2.0));
        let mut lage = Lage::bei(Punkt::mm(100, 50));
        lage.drehung = Drehung::Grad90;
        assert_eq!(
            r.platzieren(&lage),
            Form::Rechteck {
                a: Punkt::mm(98, 47),
                b: Punkt::mm(102, 53)
            }
        );
    }

    #[test]
    fn grenzen_von_kreis_und_linie() {
        let k = Form::kreis_mm((1.0, 1.0), 2.0);
        assert_eq!(k.grenzen(), (Punkt::mm(-1, -1), Punkt::mm(3, 3)));
        let l = Form::linie_mm(&[(0.0, 5.0), (-2.0, -1.0), (1.0, 0.0)]);
        assert_eq!(l.grenzen(), (Punkt::mm(-2, -1), Punkt::mm(1, 5)));
    }

    #[test]
    fn bogen_viertelkreis_und_spiegeln() {
        // Mitte (0|0), Start rechts, Ende oben (y negativ = oben am Bildschirm)
        let b = Form::bogen_mm((0.0, 0.0), (5.0, 0.0), (0.0, -5.0));
        let pkt = b.umriss();
        assert_eq!(pkt.first(), Some(&Punkt::mm(5, 0)));
        assert_eq!(pkt.last(), Some(&Punkt::mm(0, -5)));
        assert_eq!(b.grenzen(), (Punkt::mm(0, -5), Punkt::mm(5, 0)));
        // Gespiegelt: Viertelkreis links oben, wieder gegen den Uhrzeigersinn
        let mut lage = Lage::bei(Punkt::mm(0, 0));
        lage.gespiegelt = true;
        let g = b.platzieren(&lage);
        assert_eq!(g.grenzen(), (Punkt::mm(-5, -5), Punkt::mm(0, 0)));
        assert_eq!(g.umriss().first(), Some(&Punkt::mm(0, -5)));
    }

    #[test]
    fn bogen_aus_drei_punkten_richtung() {
        let (a, m, e) = (Punkt::mm(5, 0), Punkt::mm(0, -5), Punkt::mm(-5, 0));
        // Über oben: gegen den Uhrzeigersinn von rechts nach links
        assert_eq!(
            bogen_aus_drei_punkten(a, m, e),
            Some((Punkt::mm(0, 0), a, e))
        );
        // Über unten: Start und Ende getauscht
        let unten = Punkt::mm(0, 5);
        assert_eq!(
            bogen_aus_drei_punkten(a, unten, e),
            Some((Punkt::mm(0, 0), e, a))
        );
        assert_eq!(bogen_aus_drei_punkten(a, Punkt::mm(0, 0), e), None);
    }

    #[test]
    fn fuellung_umschalten_hin_und_zurueck() {
        let r = Form::rechteck_mm((0.0, 0.0), (2.0, 1.0));
        let f = r.fuellung_umschalten().unwrap();
        assert!(f.ist_gefuellt());
        assert_eq!(f.grenzen(), r.grenzen());
        let k = Form::kreis_mm((0.0, 0.0), 1.0);
        assert_eq!(
            k.fuellung_umschalten().unwrap().fuellung_umschalten(),
            Some(k)
        );
        let dreieck = Form::linie_mm(&[(0.0, 0.0), (2.0, 1.0), (0.0, 2.0), (0.0, 0.0)]);
        let voll = dreieck.fuellung_umschalten().unwrap();
        assert_eq!(
            voll,
            Form::flaeche_mm(&[(0.0, 0.0), (2.0, 1.0), (0.0, 2.0)])
        );
        assert_eq!(voll.fuellung_umschalten(), Some(dreieck));
        assert_eq!(
            Form::text_mm((0.0, 0.0), "A", 2.5).fuellung_umschalten(),
            None
        );
    }

    #[test]
    fn als_json_lesbar() {
        let k = Form::kreis_mm((0.0, 0.0), 2.5);
        let text = serde_json::to_string(&k).unwrap();
        assert_eq!(
            text,
            r#"{"form":"kreis","mitte":{"x":0,"y":0},"radius":2500000}"#
        );
    }
}
