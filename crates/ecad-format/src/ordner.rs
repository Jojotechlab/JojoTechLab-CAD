//! Daten-Ordner des Programms (Einstellungen, Bauteil-Datenbank, Vorlagen, Exporte).
//!
//! Das Programm hieß früher "ElektroCAD". Wer noch einen Ordner mit diesem Namen hat,
//! arbeitet darin weiter. Es wird nichts verschoben: So geht nichts verloren, und auch
//! ältere Programmversionen finden ihre Daten noch.

use std::path::{Path, PathBuf};

/// Neuer und alter Name eines Ordners.
#[derive(Debug, Clone, Copy)]
pub struct Ordnername {
    neu: &'static str,
    alt: &'static str,
}

/// Windows, macOS und Exporte.
pub const NORMAL: Ordnername = Ordnername {
    neu: "JojoTechLab CAD",
    alt: "ElektroCAD",
};

/// Linux: klein und ohne Leerzeichen, wie in ~/.config üblich.
pub const LINUX: Ordnername = Ordnername {
    neu: "jojotechlab-cad",
    alt: "elektrocad",
};

impl Ordnername {
    /// Ordner in `basis`: der neue, außer es gibt nur den alten.
    pub fn in_ordner(self, basis: &Path) -> PathBuf {
        let neu = basis.join(self.neu);
        let alt = basis.join(self.alt);
        if !neu.exists() && alt.is_dir() {
            alt
        } else {
            neu
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alter_ordner_bleibt_in_benutzung() {
        let basis = std::env::temp_dir().join(format!("ecad-ordner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&basis);
        let (neu, alt) = (basis.join("JojoTechLab CAD"), basis.join("ElektroCAD"));

        // Neuer Rechner: neuer Name
        assert_eq!(NORMAL.in_ordner(&basis), neu);
        // Nur der alte Ordner ist da: weiter benutzen
        std::fs::create_dir_all(&alt).unwrap();
        assert_eq!(NORMAL.in_ordner(&basis), alt);
        // Beide da: der neue gewinnt
        std::fs::create_dir_all(&neu).unwrap();
        assert_eq!(NORMAL.in_ordner(&basis), neu);

        std::fs::remove_dir_all(&basis).unwrap();
    }
}
