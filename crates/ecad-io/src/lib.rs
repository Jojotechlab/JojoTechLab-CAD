//! Import und Export: KiCad, PDF, Hersteller-Kataloge (BMEcat, CSV).

pub mod bild;
pub mod dxf;
pub mod katalog;
pub mod kicad_sym;
pub mod pdf;
pub mod png;
pub mod sexpr;

/// Name des Crates, für Diagnose und Versionsanzeige.
pub const NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_ist_gesetzt() {
        assert_eq!(NAME, "ecad-io");
    }
}
