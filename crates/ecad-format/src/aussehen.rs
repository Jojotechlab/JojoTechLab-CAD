//! Farben des Programms: helles/dunkles Fenster, Blatt, Linien, Raster.
//! Ausgaben (PDF, PNG) sind immer schwarz auf weiß.

use serde::{Deserialize, Serialize};

/// Helles oder dunkles Fenster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Thema {
    /// Wie das Betriebssystem
    #[default]
    System,
    Hell,
    Dunkel,
}

/// Farbe als Rot, Grün, Blau.
pub type Rgb = [u8; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aussehen {
    pub thema: Thema,
    pub papier: Rgb,
    pub linien: Rgb,
    pub raster: Rgb,
}

impl Aussehen {
    pub const WEISS: Aussehen = Aussehen {
        thema: Thema::System,
        papier: [252, 252, 250],
        linien: [20, 20, 20],
        raster: [205, 205, 205],
    };

    /// Fertige Blattfarben: (Name, Papier, Linien, Raster).
    pub const BLAETTER: [(&'static str, Rgb, Rgb, Rgb); 4] = [
        (
            "Weiß",
            Self::WEISS.papier,
            Self::WEISS.linien,
            Self::WEISS.raster,
        ),
        ("Creme", [250, 243, 224], [45, 35, 25], [215, 203, 175]),
        ("Dunkel", [32, 34, 38], [225, 225, 225], [75, 78, 85]),
        ("Blaupause", [20, 50, 95], [225, 235, 250], [55, 90, 145]),
    ];
}

impl Default for Aussehen {
    fn default() -> Self {
        Self::WEISS
    }
}
