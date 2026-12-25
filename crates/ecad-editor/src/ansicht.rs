//! Ansicht der Zeichenfläche: Zoom, Verschieben, Umrechnung Welt ↔ Bildschirm.
//!
//! "Welt" = Koordinaten auf dem Blatt (`Punkt`, Nanometer).
//! "Bild" = Pixel auf dem Bildschirm (`BildPunkt`, f32), relativ zur Mitte der Fläche.
//! Diese Logik kennt keine GUI-Bibliothek und ist darum einfach testbar.

use ecad_core::{Laenge, Punkt};

/// Ein Punkt auf dem Bildschirm in Pixeln, relativ zur Mitte der Zeichenfläche.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BildPunkt {
    pub x: f32,
    pub y: f32,
}

impl BildPunkt {
    pub const fn neu(x: f32, y: f32) -> BildPunkt {
        BildPunkt { x, y }
    }
}

/// Kleinster und größter Zoom (Pixel pro Millimeter).
pub const MASSSTAB_MIN: f64 = 0.02;
pub const MASSSTAB_MAX: f64 = 2000.0;

/// Mindestabstand der Rasterpunkte am Bildschirm, damit es nicht "grau" wird.
pub const RASTER_MIN_PIXEL: f64 = 8.0;

/// Was gerade zu sehen ist.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ansicht {
    /// Welt-Punkt in der Mitte der Zeichenfläche.
    pub mitte: Punkt,
    /// Zoom in Pixel pro Millimeter.
    pub massstab: f64,
}

impl Default for Ansicht {
    fn default() -> Self {
        Ansicht {
            mitte: Punkt::default(),
            massstab: 4.0,
        }
    }
}

const NM_PRO_MM: f64 = 1_000_000.0;

impl Ansicht {
    /// Welt → Bildschirm.
    pub fn zu_bild(&self, p: Punkt) -> BildPunkt {
        let dx = (p.x.0 - self.mitte.x.0) as f64 / NM_PRO_MM * self.massstab;
        let dy = (p.y.0 - self.mitte.y.0) as f64 / NM_PRO_MM * self.massstab;
        BildPunkt::neu(dx as f32, dy as f32)
    }

    /// Bildschirm → Welt (auf ganze nm gerundet).
    pub fn zu_welt(&self, b: BildPunkt) -> Punkt {
        let nm = |pixel: f32| ((pixel as f64) / self.massstab * NM_PRO_MM).round() as i64;
        Punkt::neu(
            Laenge(self.mitte.x.0 + nm(b.x)),
            Laenge(self.mitte.y.0 + nm(b.y)),
        )
    }

    /// Länge in Pixel.
    pub fn pixel(&self, l: Laenge) -> f32 {
        (l.0 as f64 / NM_PRO_MM * self.massstab) as f32
    }

    /// Verschieben um Pixel (z. B. Maus ziehen). Inhalt folgt der Maus.
    pub fn verschieben(&mut self, dx: f32, dy: f32) {
        let start = self.zu_welt(BildPunkt::neu(0.0, 0.0));
        let ziel = self.zu_welt(BildPunkt::neu(dx, dy));
        self.mitte = self.mitte - (ziel - start);
    }

    /// Zoomen um `faktor` (> 1 = näher ran). Der Welt-Punkt unter `um`
    /// (z. B. der Mauszeiger) bleibt an derselben Stelle.
    pub fn zoomen(&mut self, faktor: f64, um: BildPunkt) {
        if !(faktor.is_finite() && faktor > 0.0) {
            return;
        }
        let vorher = self.zu_welt(um);
        self.massstab = (self.massstab * faktor).clamp(MASSSTAB_MIN, MASSSTAB_MAX);
        let nachher = self.zu_welt(um);
        self.mitte = self.mitte + (vorher - nachher);
    }

    /// Sichtbarer Welt-Bereich (links oben, rechts unten) für eine Fläche
    /// mit `breite` × `hoehe` Pixeln.
    pub fn sichtbar(&self, breite: f32, hoehe: f32) -> (Punkt, Punkt) {
        (
            self.zu_welt(BildPunkt::neu(-breite / 2.0, -hoehe / 2.0)),
            self.zu_welt(BildPunkt::neu(breite / 2.0, hoehe / 2.0)),
        )
    }

    /// Raster für die Anzeige: `raster` so oft verdoppeln, bis die Punkte
    /// mindestens `RASTER_MIN_PIXEL` auseinander liegen.
    pub fn anzeige_raster(&self, raster: Laenge) -> Laenge {
        assert!(raster.0 > 0, "Raster muss größer als 0 sein");
        let mut r = raster;
        while (self.pixel(r) as f64) < RASTER_MIN_PIXEL {
            r = Laenge(r.0 * 2);
        }
        r
    }

    /// Ansicht so einstellen, dass der Bereich `min`..`max` in die Fläche passt
    /// (mit etwas Rand).
    pub fn einpassen(&mut self, min: Punkt, max: Punkt, breite: f32, hoehe: f32) {
        let w = ((max.x.0 - min.x.0).abs() as f64 / NM_PRO_MM).max(1.0);
        let h = ((max.y.0 - min.y.0).abs() as f64 / NM_PRO_MM).max(1.0);
        let rand = 0.9;
        self.massstab = (breite as f64 / w * rand)
            .min(hoehe as f64 / h * rand)
            .clamp(MASSSTAB_MIN, MASSSTAB_MAX);
        self.mitte = Punkt::neu(
            Laenge(min.x.0 + (max.x.0 - min.x.0) / 2),
            Laenge(min.y.0 + (max.y.0 - min.y.0) / 2),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nah(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn hin_und_zurueck() {
        let a = Ansicht {
            mitte: Punkt::mm(100, 50),
            massstab: 4.0,
        };
        let p = Punkt::mm(110, 45);
        let b = a.zu_bild(p);
        assert!(nah(b.x, 40.0) && nah(b.y, -20.0));
        assert_eq!(a.zu_welt(b), p);
    }

    #[test]
    fn verschieben_folgt_der_maus() {
        let mut a = Ansicht::default();
        let p = Punkt::mm(10, 10);
        let vorher = a.zu_bild(p);
        a.verschieben(30.0, -12.0);
        let nachher = a.zu_bild(p);
        assert!(nah(nachher.x - vorher.x, 30.0));
        assert!(nah(nachher.y - vorher.y, -12.0));
    }

    #[test]
    fn zoom_haelt_punkt_unter_maus() {
        let mut a = Ansicht::default();
        let maus = BildPunkt::neu(120.0, -80.0);
        let welt = a.zu_welt(maus);
        a.zoomen(2.5, maus);
        assert_eq!(a.massstab, 10.0);
        let b = a.zu_bild(welt);
        assert!(nah(b.x, maus.x) && nah(b.y, maus.y));
    }

    #[test]
    fn zoom_hat_grenzen() {
        let mut a = Ansicht::default();
        a.zoomen(1e9, BildPunkt::default());
        assert_eq!(a.massstab, MASSSTAB_MAX);
        a.zoomen(1e-12, BildPunkt::default());
        assert_eq!(a.massstab, MASSSTAB_MIN);
        a.zoomen(f64::NAN, BildPunkt::default());
        assert_eq!(a.massstab, MASSSTAB_MIN);
    }

    #[test]
    fn raster_wird_bei_kleinem_zoom_groeber() {
        let raster = Laenge::mm_f(2.5);
        let mut a = Ansicht {
            mitte: Punkt::default(),
            massstab: 4.0,
        }; // 2,5 mm = 10 px
        assert_eq!(a.anzeige_raster(raster), raster);
        a.massstab = 1.0; // 2,5 mm = 2,5 px → 5 → 10 mm
        assert_eq!(a.anzeige_raster(raster), Laenge::mm(10)); // 10 mm = 10 px ≥ 8
    }

    #[test]
    fn sichtbarer_bereich_und_einpassen() {
        let mut a = Ansicht {
            mitte: Punkt::mm(0, 0),
            massstab: 2.0,
        };
        let (lo, ro) = a.sichtbar(400.0, 200.0);
        assert_eq!((lo, ro), (Punkt::mm(-100, -50), Punkt::mm(100, 50)));
        a.einpassen(Punkt::mm(0, 0), Punkt::mm(420, 297), 840.0, 594.0); // A3 quer
        assert_eq!(a.mitte, Punkt::neu(Laenge::mm(210), Laenge::mm_f(148.5)));
        assert!((a.massstab - 1.8).abs() < 1e-9);
    }
}
