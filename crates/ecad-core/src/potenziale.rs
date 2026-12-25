//! Potenziale und Potenzialschienen.
//!
//! - Ein `Potenzial` ist ein Name mit Art und Farbe, z. B. "L1", "N", "PE", "24V+".
//!   Es gilt im ganzen Projekt: gleicher Name = gleiches Netz, auch über Blätter.
//! - Eine `Schiene` ist eine waagerechte Linie über das Blatt, die zu einem
//!   Potenzial gehört (wie die Linien oben/unten im Stromlaufplan).
//! - Leitungen und Pins, die auf einer Schiene enden, gehören zu diesem Potenzial.

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Punkt};
use crate::modell::Id;

/// Art des Potenzials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    /// Wechsel-/Drehstrom: Außenleiter L1, L2, L3
    Aussenleiter,
    /// Neutralleiter N
    Neutralleiter,
    /// Schutzleiter PE (sicherheitsrelevant!)
    Schutzleiter,
    /// Gleichspannung Plus, z. B. 24V+
    Plus,
    /// Gleichspannung Minus/Bezug, z. B. 24V-
    Minus,
    /// Sonstiges
    Sonstiges,
}

impl Art {
    pub const ALLE: [Art; 6] = [
        Art::Aussenleiter,
        Art::Neutralleiter,
        Art::Schutzleiter,
        Art::Plus,
        Art::Minus,
        Art::Sonstiges,
    ];

    /// Deutscher Name für die Anzeige.
    pub fn name(self) -> &'static str {
        match self {
            Art::Aussenleiter => "Außenleiter",
            Art::Neutralleiter => "Neutralleiter",
            Art::Schutzleiter => "Schutzleiter",
            Art::Plus => "Gleichspannung +",
            Art::Minus => "Gleichspannung −",
            Art::Sonstiges => "Sonstiges",
        }
    }
}

/// Farbe als RGB (nur Anzeige, keine Norm-Pflicht).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Farbe(pub u8, pub u8, pub u8);

/// Ein Potenzial im Projekt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Potenzial {
    /// Eindeutiger Name, z. B. "L1".
    pub name: String,
    pub art: Art,
    pub farbe: Farbe,
}

impl Potenzial {
    pub fn neu(name: impl Into<String>, art: Art, farbe: Farbe) -> Potenzial {
        Potenzial {
            name: name.into(),
            art,
            farbe,
        }
    }

    /// Übliche Potenziale. Farben angelehnt an die Aderfarben (IEC 60445):
    /// L1 braun, L2 schwarz, L3 grau, N blau, PE grün-gelb (hier grün).
    /// 24V+ rot und 24V- blau sind nur ein Vorschlag (im Betrieb oft anders).
    pub fn standard() -> Vec<Potenzial> {
        vec![
            Potenzial::neu("L1", Art::Aussenleiter, Farbe(139, 69, 19)),
            Potenzial::neu("L2", Art::Aussenleiter, Farbe(30, 30, 30)),
            Potenzial::neu("L3", Art::Aussenleiter, Farbe(128, 128, 128)),
            Potenzial::neu("N", Art::Neutralleiter, Farbe(30, 90, 200)),
            Potenzial::neu("PE", Art::Schutzleiter, Farbe(40, 150, 60)),
            Potenzial::neu("24V+", Art::Plus, Farbe(200, 30, 30)),
            Potenzial::neu("24V-", Art::Minus, Farbe(30, 60, 160)),
        ]
    }
}

/// Eine Potenzialschiene: waagerechte Linie von `von` bis `bis` auf Höhe `y`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schiene {
    pub id: Id,
    /// Name des Potenzials, z. B. "L1".
    pub potenzial: String,
    pub y: Laenge,
    pub von: Laenge,
    pub bis: Laenge,
    /// Seitenverweis links ("woher") von Hand. `None` = automatisch, "-" = ausblenden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verweis_links: Option<String>,
    /// Seitenverweis rechts ("wohin") von Hand. `None` = automatisch, "-" = ausblenden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verweis_rechts: Option<String>,
}

impl Schiene {
    /// Anfang und Ende als Strecke.
    pub fn strecke(&self) -> (Punkt, Punkt) {
        (Punkt::neu(self.von, self.y), Punkt::neu(self.bis, self.y))
    }
}

/// Fertige Schienen-Sätze (Knopf "Satz einfügen").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchienenSatz {
    /// L1, L2, L3 oben; N, PE unten
    Drehstrom,
    /// L1 oben; N, PE unten
    Wechselstrom,
    /// 24V+ oben; 24V- unten
    Steuerspannung,
}

impl SchienenSatz {
    pub const ALLE: [SchienenSatz; 3] = [
        SchienenSatz::Drehstrom,
        SchienenSatz::Wechselstrom,
        SchienenSatz::Steuerspannung,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SchienenSatz::Drehstrom => "Drehstrom (L1 L2 L3 / N PE)",
            SchienenSatz::Wechselstrom => "Wechselstrom (L1 / N PE)",
            SchienenSatz::Steuerspannung => "Steuerspannung (24V+ / 24V-)",
        }
    }

    /// Namen oben und unten (von außen nach innen gezählt).
    pub fn namen(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            SchienenSatz::Drehstrom => (&["L1", "L2", "L3"], &["N", "PE"]),
            SchienenSatz::Wechselstrom => (&["L1"], &["N", "PE"]),
            SchienenSatz::Steuerspannung => (&["24V+"], &["24V-"]),
        }
    }
}

/// Abstand zwischen zwei Schienen eines Satzes.
pub const SCHIENEN_ABSTAND: Laenge = Laenge::mm(5);
