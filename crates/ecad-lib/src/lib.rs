//! Bauteil-Datenbank (SQLite): Symbol, Footprint, Hersteller, Artikelnummer.

pub mod beispiel;
pub mod datenbank;
pub mod grundsymbole;
mod leitungsschutz;
pub mod messplan;

pub use datenbank::{
    Datenbank, DbFehler, Eintrag, ImportErgebnis, KatalogEintrag, KatalogImport, Suche, Treffer,
};
pub use grundsymbole::grundsymbole;

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_ist_gesetzt() {
        assert_eq!(NAME, "ecad-lib");
    }
}
