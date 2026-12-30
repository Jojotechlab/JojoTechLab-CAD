//! Grundtypen für Koordinaten.
//!
//! Längen werden als ganze Zahl in Nanometern gespeichert (wie KiCad).
//! So gibt es keine Rundungsfehler, auch nicht bei sehr großen Plänen.

use std::ops::{Add, Neg, Sub};

use serde::{Deserialize, Serialize};

/// Eine Länge in Nanometern (nm). 1 mm = 1_000_000 nm.
///
/// `i64` reicht für ±9_000 km: genug für jeden Plan und jeden Schaltschrank.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Laenge(pub i64);

impl Laenge {
    /// Null-Länge.
    pub const NULL: Laenge = Laenge(0);

    const NM_PRO_MM: i64 = 1_000_000;
    const NM_PRO_MIL: i64 = 25_400; // 1 mil = 0,0254 mm (Platinen-Raster)

    /// Länge aus ganzen Millimetern.
    pub const fn mm(wert: i64) -> Laenge {
        Laenge(wert * Self::NM_PRO_MM)
    }

    /// Länge aus Millimetern mit Komma, auf ganze nm gerundet.
    pub fn mm_f(wert: f64) -> Laenge {
        Laenge((wert * Self::NM_PRO_MM as f64).round() as i64)
    }

    /// Länge aus mil (tausendstel Zoll), für Platinen.
    pub const fn mil(wert: i64) -> Laenge {
        Laenge(wert * Self::NM_PRO_MIL)
    }

    /// Wert in Millimetern (für Anzeige).
    pub fn als_mm(self) -> f64 {
        self.0 as f64 / Self::NM_PRO_MM as f64
    }

    /// Auf das nächste Vielfache von `raster` runden (Fang-Funktion).
    /// Halbe Werte werden von der Null weg gerundet.
    pub fn auf_raster(self, raster: Laenge) -> Laenge {
        assert!(raster.0 > 0, "Raster muss größer als 0 sein");
        let r = raster.0;
        let rest = self.0.rem_euclid(r);
        let unten = self.0 - rest;
        // Genau in der Mitte: von der Null weg runden (symmetrisch für ±).
        let nach_oben = if rest * 2 == r {
            self.0 > 0
        } else {
            rest * 2 > r
        };
        Laenge(if nach_oben { unten + r } else { unten })
    }
}

impl Add for Laenge {
    type Output = Laenge;
    fn add(self, o: Laenge) -> Laenge {
        Laenge(self.0 + o.0)
    }
}

impl Sub for Laenge {
    type Output = Laenge;
    fn sub(self, o: Laenge) -> Laenge {
        Laenge(self.0 - o.0)
    }
}

impl Neg for Laenge {
    type Output = Laenge;
    fn neg(self) -> Laenge {
        Laenge(-self.0)
    }
}

/// Ein Punkt auf dem Blatt. X nach rechts, Y nach unten (wie am Bildschirm).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Punkt {
    pub x: Laenge,
    pub y: Laenge,
}

impl Punkt {
    /// Punkt aus zwei Längen.
    pub const fn neu(x: Laenge, y: Laenge) -> Punkt {
        Punkt { x, y }
    }

    /// Punkt aus ganzen Millimetern.
    pub const fn mm(x: i64, y: i64) -> Punkt {
        Punkt::neu(Laenge::mm(x), Laenge::mm(y))
    }

    /// Punkt aus Millimetern mit Komma (z. B. 2.5).
    pub fn mm_f(x: f64, y: f64) -> Punkt {
        Punkt::neu(Laenge::mm_f(x), Laenge::mm_f(y))
    }

    /// Beide Koordinaten auf das Raster setzen.
    pub fn auf_raster(self, raster: Laenge) -> Punkt {
        Punkt::neu(self.x.auf_raster(raster), self.y.auf_raster(raster))
    }
}

impl Add for Punkt {
    type Output = Punkt;
    fn add(self, o: Punkt) -> Punkt {
        Punkt::neu(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Punkt {
    type Output = Punkt;
    fn sub(self, o: Punkt) -> Punkt {
        Punkt::neu(self.x - o.x, self.y - o.y)
    }
}

/// Drehung eines Bauteils in 90°-Schritten (gegen den Uhrzeigersinn).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Drehung {
    #[default]
    #[serde(rename = "0")]
    Grad0,
    #[serde(rename = "90")]
    Grad90,
    #[serde(rename = "180")]
    Grad180,
    #[serde(rename = "270")]
    Grad270,
}

impl Drehung {
    /// Um 90° weiterdrehen (gegen den Uhrzeigersinn).
    pub fn weiter(self) -> Drehung {
        match self {
            Drehung::Grad0 => Drehung::Grad90,
            Drehung::Grad90 => Drehung::Grad180,
            Drehung::Grad180 => Drehung::Grad270,
            Drehung::Grad270 => Drehung::Grad0,
        }
    }
}

/// Lage eines Bauteils auf dem Blatt: Position, Drehung, Spiegelung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Lage {
    pub position: Punkt,
    // Standardwerte werden nicht gespeichert: kürzere Dateien, kleinere Git-Diffs.
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub drehung: Drehung,
    /// An der senkrechten Achse spiegeln (vor dem Drehen).
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub gespiegelt: bool,
}

impl Lage {
    /// Lage nur mit Position (keine Drehung, nicht gespiegelt).
    pub const fn bei(position: Punkt) -> Lage {
        Lage {
            position,
            drehung: Drehung::Grad0,
            gespiegelt: false,
        }
    }

    /// Spiegeln, wie man es auf dem Blatt sieht: `seitlich` tauscht links und
    /// rechts, sonst oben und unten. Eine Drehung läuft danach andersherum.
    pub fn spiegeln(&mut self, seitlich: bool) {
        use Drehung::*;
        self.gespiegelt = !self.gespiegelt;
        self.drehung = match (self.drehung, seitlich) {
            (Grad0, true) | (Grad180, false) => Grad0,
            (Grad180, true) | (Grad0, false) => Grad180,
            (Grad270, true) | (Grad90, false) => Grad90,
            (Grad90, true) | (Grad270, false) => Grad270,
        };
    }

    /// Einen Punkt aus Symbol-Koordinaten in Blatt-Koordinaten umrechnen.
    /// Reihenfolge: spiegeln, drehen, verschieben.
    pub fn anwenden(&self, p: Punkt) -> Punkt {
        let x = if self.gespiegelt { -p.x } else { p.x };
        let y = p.y;
        // Y zeigt nach unten: "gegen den Uhrzeigersinn" am Bildschirm.
        let (dx, dy) = match self.drehung {
            Drehung::Grad0 => (x, y),
            Drehung::Grad90 => (y, -x),
            Drehung::Grad180 => (-x, -y),
            Drehung::Grad270 => (-y, x),
        };
        self.position + Punkt::neu(dx, dy)
    }
}

fn ist_standard<T: Default + PartialEq>(wert: &T) -> bool {
    *wert == T::default()
}

/// Liegt `p` auf der Strecke von `a` nach `b` (Endpunkte eingeschlossen)?
/// Rechnet mit ganzen Zahlen (i128), also ohne Rundungsfehler.
pub fn auf_strecke(p: Punkt, a: Punkt, b: Punkt) -> bool {
    let (px, py) = (p.x.0 as i128, p.y.0 as i128);
    let (ax, ay) = (a.x.0 as i128, a.y.0 as i128);
    let (bx, by) = (b.x.0 as i128, b.y.0 as i128);
    // Kreuzprodukt = 0: p liegt auf der Geraden durch a und b.
    let kreuz = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
    kreuz == 0 && px >= ax.min(bx) && px <= ax.max(bx) && py >= ay.min(by) && py <= ay.max(by)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lage_drehen_und_spiegeln() {
        let pin = Punkt::mm(10, 0); // Pin 10 mm rechts vom Symbol-Ursprung
        let mut lage = Lage::bei(Punkt::mm(100, 50));
        assert_eq!(lage.anwenden(pin), Punkt::mm(110, 50));
        lage.drehung = Drehung::Grad90;
        assert_eq!(lage.anwenden(pin), Punkt::mm(100, 40)); // zeigt nach oben
        lage.drehung = Drehung::Grad180;
        assert_eq!(lage.anwenden(pin), Punkt::mm(90, 50));
        lage.drehung = Drehung::Grad270;
        assert_eq!(lage.anwenden(pin), Punkt::mm(100, 60));
        lage.drehung = Drehung::Grad0;
        lage.gespiegelt = true;
        assert_eq!(lage.anwenden(pin), Punkt::mm(90, 50));
    }

    #[test]
    fn punkt_auf_strecke() {
        let (a, b) = (Punkt::mm(0, 0), Punkt::mm(10, 0));
        assert!(auf_strecke(Punkt::mm(5, 0), a, b));
        assert!(auf_strecke(a, a, b));
        assert!(!auf_strecke(Punkt::mm(11, 0), a, b));
        assert!(!auf_strecke(Punkt::mm(5, 1), a, b));
        assert!(auf_strecke(Punkt::mm(5, 5), a, Punkt::mm(10, 10)));
    }

    #[test]
    fn umrechnung_mm_und_mil() {
        assert_eq!(Laenge::mm(1).0, 1_000_000);
        assert_eq!(Laenge::mil(100), Laenge::mm_f(2.54));
        assert_eq!(Laenge::mm_f(2.5).als_mm(), 2.5);
    }

    #[test]
    fn rechnen_mit_laengen() {
        assert_eq!(Laenge::mm(3) + Laenge::mm(2), Laenge::mm(5));
        assert_eq!(Laenge::mm(3) - Laenge::mm(5), Laenge::mm(-2));
        assert_eq!(-Laenge::mm(4), Laenge::mm(-4));
    }

    #[test]
    fn fang_auf_raster() {
        let raster = Laenge::mm_f(2.5);
        assert_eq!(Laenge::mm_f(3.6).auf_raster(raster), Laenge::mm_f(2.5));
        assert_eq!(Laenge::mm_f(3.8).auf_raster(raster), Laenge::mm(5));
        assert_eq!(Laenge::mm_f(-3.8).auf_raster(raster), Laenge::mm(-5));
        // Genau in der Mitte: von der Null weg, auf beiden Seiten gleich.
        assert_eq!(Laenge::mm_f(1.25).auf_raster(raster), Laenge::mm_f(2.5));
        assert_eq!(Laenge::mm_f(-1.25).auf_raster(raster), Laenge::mm_f(-2.5));
    }

    #[test]
    fn punkt_auf_raster() {
        let p = Punkt::neu(Laenge::mm_f(3.8), Laenge::mm_f(-1.1));
        assert_eq!(p.auf_raster(Laenge::mm_f(2.5)), Punkt::mm(5, 0));
    }

    #[test]
    fn grosse_plaene_ohne_ueberlauf() {
        // 10 km Abstand: weit mehr als jeder Plan braucht.
        let weit = Punkt::mm(10_000_000, 10_000_000);
        assert_eq!((weit - weit), Punkt::default());
    }

    #[test]
    #[should_panic(expected = "Raster muss größer als 0 sein")]
    fn raster_null_ist_fehler() {
        Laenge::mm(1).auf_raster(Laenge::NULL);
    }
}
