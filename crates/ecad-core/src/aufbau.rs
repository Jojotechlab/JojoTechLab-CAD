//! Schrank-Aufbau (2D, Ansicht von vorn): Montageplatten mit Hutschienen,
//! Kabelkanälen und eingebauten Geräten.
//!
//! ```text
//!  ┌──────────────── Montageplatte 600 × 800 ────────────────┐
//!  │ ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒ Kabelkanal ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒ │
//!  │ ▒  [-Q1][-F1][-K1 ]          Hutschiene 35 mm         ▒ │
//!  │ ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒ │
//!  │ ▒  |||||||| -X1                                        ▒ │
//!  └──────────────────────────────────────────────────────────┘
//! ```
//!
//! Koordinaten: Ursprung links oben auf der Platte, y nach unten (wie im Plan).
//! Gespeichert werden nur Lage und Maße; welches Gerät zu welchem Kennzeichen
//! gehört, kommt aus dem Stromlaufplan.

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Punkt};

/// Höhe einer Hutschiene (TS 35).
pub const SCHIENE_HOEHE: Laenge = Laenge::mm(35);

/// Eine Montageplatte im Schrank.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Montageplatte {
    /// Name, z. B. "Platte 1" oder "+S1 Montageplatte"
    pub name: String,
    pub breite: Laenge,
    pub hoehe: Laenge,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schienen: Vec<Hutschiene>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kanaele: Vec<Kanal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub geraete: Vec<Einbau>,
}

/// Hutschiene (waagerecht). `y` = Mitte der Schiene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Hutschiene {
    pub y: Laenge,
    pub von: Laenge,
    pub bis: Laenge,
}

/// Kabelkanal als Rechteck (zwei Ecken).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Kanal {
    pub a: Punkt,
    pub b: Punkt,
}

/// Ein eingebautes Gerät (oder eine Klemme) auf der Platte.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Einbau {
    /// Kennzeichen aus dem Plan, z. B. "-Q1" oder bei Klemmen "-X1:3"
    pub kennzeichen: String,
    /// Linke obere Ecke
    pub position: Punkt,
    pub breite: Laenge,
    pub hoehe: Laenge,
}

/// Rechteck in mm: (links, oben, rechts, unten).
pub type RechteckMm = (f64, f64, f64, f64);

impl Hutschiene {
    pub fn rechteck_mm(&self) -> RechteckMm {
        let h = SCHIENE_HOEHE.als_mm() / 2.0;
        (
            self.von.als_mm(),
            self.y.als_mm() - h,
            self.bis.als_mm(),
            self.y.als_mm() + h,
        )
    }

    /// Länge in mm.
    pub fn laenge_mm(&self) -> f64 {
        (self.bis - self.von).als_mm()
    }
}

impl Kanal {
    pub fn rechteck_mm(&self) -> RechteckMm {
        let (ax, ay, bx, by) = (
            self.a.x.als_mm(),
            self.a.y.als_mm(),
            self.b.x.als_mm(),
            self.b.y.als_mm(),
        );
        (ax.min(bx), ay.min(by), ax.max(bx), ay.max(by))
    }
}

impl Einbau {
    pub fn rechteck_mm(&self) -> RechteckMm {
        let (x, y) = (self.position.x.als_mm(), self.position.y.als_mm());
        (x, y, x + self.breite.als_mm(), y + self.hoehe.als_mm())
    }

    /// Mitte in mm.
    pub fn mitte_mm(&self) -> (f64, f64) {
        let (l, o, r, u) = self.rechteck_mm();
        ((l + r) / 2.0, (o + u) / 2.0)
    }
}

/// Überschneiden sich zwei Rechtecke (Berühren zählt nicht)?
pub fn ueberlappen(a: RechteckMm, b: RechteckMm) -> bool {
    const EPS: f64 = 1e-6;
    a.0 < b.2 - EPS && b.0 < a.2 - EPS && a.1 < b.3 - EPS && b.1 < a.3 - EPS
}

impl Montageplatte {
    /// Leere Platte ohne Schienen und Kanäle.
    pub fn leer(name: impl Into<String>, breite_mm: i64, hoehe_mm: i64) -> Montageplatte {
        Montageplatte {
            name: name.into(),
            breite: Laenge::mm(breite_mm),
            hoehe: Laenge::mm(hoehe_mm),
            ..Default::default()
        }
    }

    /// Gerät mit diesem Kennzeichen.
    pub fn einbau(&self, kennzeichen: &str) -> Option<&Einbau> {
        self.geraete.iter().find(|e| e.kennzeichen == kennzeichen)
    }

    /// Schiene, auf deren Höhe die Mitte des Geräts liegt.
    pub fn schiene_von(&self, e: &Einbau) -> Option<usize> {
        let (mx, my) = e.mitte_mm();
        self.schienen.iter().position(|s| {
            let (l, o, r, u) = s.rechteck_mm();
            mx >= l && mx <= r && my >= o && my <= u
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechtecke_und_schiene() {
        let mut p = Montageplatte::leer("P", 600, 800);
        p.schienen.push(Hutschiene {
            y: Laenge::mm(200),
            von: Laenge::mm(100),
            bis: Laenge::mm(500),
        });
        let e = Einbau {
            kennzeichen: "-Q1".into(),
            position: Punkt::mm(120, 155),
            breite: Laenge::mm(45),
            hoehe: Laenge::mm(90),
        };
        assert_eq!(e.rechteck_mm(), (120.0, 155.0, 165.0, 245.0));
        assert_eq!(p.schiene_von(&e), Some(0));
        assert_eq!(p.schienen[0].laenge_mm(), 400.0);
        // Nebeneinander berühren = keine Überlappung
        assert!(!ueberlappen(e.rechteck_mm(), (165.0, 155.0, 200.0, 245.0)));
        assert!(ueberlappen(e.rechteck_mm(), (160.0, 155.0, 200.0, 245.0)));
        p.geraete.push(e);
        assert!(p.einbau("-Q1").is_some());
        let json = serde_json::to_string(&p).unwrap();
        let zurueck: Montageplatte = serde_json::from_str(&json).unwrap();
        assert_eq!(zurueck, p);
    }
}
