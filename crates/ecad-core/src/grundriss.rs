//! Grundriss für Installationspläne: Räume als Rechtecke mit Name und Fläche.

use serde::{Deserialize, Serialize};

use crate::geometrie::Punkt;
use crate::modell::Id;

/// Ein Raum im Grundriss (Rechteck, Ecken `min` oben links, `max` unten rechts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raum {
    pub id: Id,
    pub name: String,
    pub min: Punkt,
    pub max: Punkt,
}

impl Raum {
    /// Raum aus zwei beliebigen Ecken.
    pub fn neu(id: Id, name: impl Into<String>, a: Punkt, b: Punkt) -> Raum {
        Raum {
            id,
            name: name.into(),
            min: Punkt::neu(a.x.min(b.x), a.y.min(b.y)),
            max: Punkt::neu(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    /// Liegt der Punkt im Raum (Rand zählt mit)?
    pub fn enthaelt(&self, p: Punkt) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    /// Breite und Tiefe in Metern (echte Größe), bei Maßstab 1:`massstab`.
    pub fn masse_m(&self, massstab: u32) -> (f64, f64) {
        let m = massstab.max(1) as f64 / 1000.0;
        (
            (self.max.x - self.min.x).als_mm() * m,
            (self.max.y - self.min.y).als_mm() * m,
        )
    }

    /// Fläche in m² (echte Größe), bei Maßstab 1:`massstab`.
    pub fn flaeche_m2(&self, massstab: u32) -> f64 {
        let (b, t) = self.masse_m(massstab);
        b * t
    }
}

/// Zahl mit Komma und 1–2 Stellen, z. B. "18,5" (für m² und m).
pub fn zahl(wert: f64, stellen: usize) -> String {
    format!("{wert:.stellen$}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flaeche_im_massstab() {
        // 100 × 80 mm auf dem Blatt bei 1:50 = 5 m × 4 m = 20 m²
        let r = Raum::neu(Id(1), "Wohnzimmer", Punkt::mm(120, 110), Punkt::mm(20, 30));
        assert_eq!(r.min, Punkt::mm(20, 30));
        assert_eq!(r.masse_m(50), (5.0, 4.0));
        assert_eq!(zahl(r.flaeche_m2(50), 1), "20,0");
        assert!(r.enthaelt(Punkt::mm(50, 50)));
        assert!(!r.enthaelt(Punkt::mm(10, 50)));
    }
}
