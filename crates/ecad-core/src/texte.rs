//! Freie Texte auf dem Blatt, z. B. "Not-Halt-Kreis" oder "{blattname}".

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Punkt};
use crate::modell::Id;

/// Übliche Texthöhe im Plan.
pub const TEXT_HOEHE: Laenge = Laenge(3_500_000); // 3,5 mm

/// Ein Text. Position = links, Mitte der ersten Zeile. Mehrere Zeilen sind erlaubt,
/// {variablen} werden beim Anzeigen ersetzt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Textfeld {
    pub id: Id,
    pub position: Punkt,
    pub text: String,
    pub hoehe: Laenge,
}

impl Textfeld {
    /// Zeilen mit ihrer Position (Zeilenabstand 1,5 × Texthöhe).
    pub fn zeilen<'a>(&self, text: &'a str) -> Vec<(Punkt, &'a str)> {
        text.lines()
            .enumerate()
            .map(|(i, z)| {
                let y = Laenge(self.position.y.0 + self.hoehe.0 * 3 / 2 * i as i64);
                (Punkt::neu(self.position.x, y), z)
            })
            .collect()
    }

    /// Ungefähres Rechteck (min, max), zum Anklicken und Markieren.
    pub fn grenzen(&self) -> (Punkt, Punkt) {
        let zeilen = self.text.lines().count().max(1) as i64;
        let laengste = self.text.lines().map(|z| z.chars().count()).max();
        // Ein Zeichen ist im Mittel etwa 0,7 × so breit wie hoch
        let breite = laengste.unwrap_or(0).max(2) as i64 * self.hoehe.0 * 7 / 10;
        let halb = Laenge(self.hoehe.0 * 7 / 10);
        (
            Punkt::neu(self.position.x, self.position.y - halb),
            Punkt::neu(
                self.position.x + Laenge(breite),
                self.position.y + halb + Laenge(self.hoehe.0 * 3 / 2 * (zeilen - 1)),
            ),
        )
    }
}
