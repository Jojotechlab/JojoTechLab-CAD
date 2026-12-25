//! Editor-Basis: Zeichenfläche, Auswahl, Raster, Fang, Verbinden, Rückgängig/Wiederholen.
//!
//! Noch ohne GUI-Bibliothek: die Logik bleibt so testbar.

pub mod ansicht;
pub mod auswahl;
pub mod fang;
pub mod formblatt_editor;
pub mod projekt_verlauf;
pub mod symbol_editor;
pub mod symbol_vorlagen;
pub mod verlauf;

pub use ansicht::{Ansicht, BildPunkt};
pub use auswahl::{Treffer, rechtwinklig, treffer};
pub use projekt_verlauf::ProjektVerlauf;
pub use verlauf::Verlauf;

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_ist_gesetzt() {
        assert_eq!(NAME, "ecad-editor");
    }
}
