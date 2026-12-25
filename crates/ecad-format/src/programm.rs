//! Einstellungen des Programms (nicht des Projekts): Stufe und eingeschaltete Module.
//!
//! Liegt als kleine JSON-Datei neben dem Vorlagen-Ordner:
//! ```json
//! { "format": "elektrocad-einstellungen", "version": 1,
//!   "stufe": "einsteiger", "module": { "haus": true, "schrank": false, "platine": false } }
//! ```

use std::path::{Path, PathBuf};

use crate::aussehen::Aussehen;
use serde::{Deserialize, Serialize};

use crate::{LadeFehler, sicher_schreiben};

/// Kennung am Dateianfang.
pub const EINSTELLUNGEN_KENNUNG: &str = "elektrocad-einstellungen";
/// Version der Einstellungs-Datei.
pub const EINSTELLUNGEN_VERSION: u32 = 1;

/// Wie viel Erfahrung hat der Benutzer? Höhere Stufe = mehr Werkzeuge.
/// Die Reihenfolge ist wichtig: `stufe >= Stufe::Fortgeschritten` wird verglichen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stufe {
    Einsteiger,
    Fortgeschritten,
    Profi,
}

impl Stufe {
    pub const ALLE: [Stufe; 3] = [Stufe::Einsteiger, Stufe::Fortgeschritten, Stufe::Profi];

    pub fn name(self) -> &'static str {
        match self {
            Stufe::Einsteiger => "Einsteiger",
            Stufe::Fortgeschritten => "Fortgeschritten",
            Stufe::Profi => "Profi",
        }
    }
}

/// Welche Fach-Module sind eingeschaltet?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Module {
    pub haus: bool,
    pub schrank: bool,
    pub platine: bool,
}

impl Module {
    pub const ALLE_AN: Module = Module {
        haus: true,
        schrank: true,
        platine: true,
    };

    /// Ist mindestens ein Modul an?
    pub fn eins_an(self) -> bool {
        self.haus || self.schrank || self.platine
    }
}

/// Einstellungen des Programms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Programm {
    pub stufe: Stufe,
    pub module: Module,
    /// Farben (hell/dunkel, Blatt, Linien)
    pub aussehen: Aussehen,
}

/// Ohne Einstellung ist alles sichtbar.
impl Default for Programm {
    fn default() -> Self {
        Programm {
            stufe: Stufe::Profi,
            module: Module::ALLE_AN,
            aussehen: Aussehen::WEISS,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Huelle {
    format: String,
    version: u32,
    stufe: Stufe,
    module: Module,
    #[serde(default)]
    aussehen: Aussehen,
}

impl Programm {
    /// Als JSON-Text.
    pub fn als_text(&self) -> String {
        let h = Huelle {
            format: EINSTELLUNGEN_KENNUNG.into(),
            version: EINSTELLUNGEN_VERSION,
            stufe: self.stufe,
            module: self.module,
            aussehen: self.aussehen,
        };
        let mut t = serde_json::to_string_pretty(&h)
            .expect("Einstellungen sind immer als JSON darstellbar");
        t.push('\n');
        t
    }

    /// Aus JSON-Text lesen. Sind alle Module aus, werden alle eingeschaltet.
    pub fn aus_text(text: &str) -> Result<Programm, LadeFehler> {
        let h: Huelle = serde_json::from_str(text)?;
        if h.format != EINSTELLUNGEN_KENNUNG {
            return Err(LadeFehler::FalschesFormat(h.format));
        }
        if h.version > EINSTELLUNGEN_VERSION {
            return Err(LadeFehler::ZuNeu(h.version));
        }
        Ok(Programm {
            stufe: h.stufe,
            module: if h.module.eins_an() {
                h.module
            } else {
                Module::ALLE_AN
            },
            aussehen: h.aussehen,
        })
    }

    /// Laden. `Ok(None)` = es gibt noch keine Datei (erster Start).
    pub fn laden(pfad: &Path) -> Result<Option<Programm>, LadeFehler> {
        match std::fs::read_to_string(pfad) {
            Ok(t) => Programm::aus_text(&t).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Speichern; der Ordner wird bei Bedarf angelegt.
    pub fn speichern(&self, pfad: &Path) -> Result<(), LadeFehler> {
        if let Some(ordner) = pfad.parent() {
            std::fs::create_dir_all(ordner)?;
        }
        sicher_schreiben(pfad, self.als_text())?;
        Ok(())
    }
}

/// Pfad der Einstellungs-Datei: ELEKTROCAD_EINSTELLUNGEN, sonst neben dem Vorlagen-Ordner.
pub fn einstellungen_pfad() -> Option<PathBuf> {
    std::env::var_os("ELEKTROCAD_EINSTELLUNGEN")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            crate::vorlage::vorlagen_ordner().map(|o| o.with_file_name("einstellungen.json"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stufen_sind_geordnet() {
        assert!(Stufe::Einsteiger < Stufe::Fortgeschritten);
        assert!(Stufe::Fortgeschritten < Stufe::Profi);
    }

    #[test]
    fn datei_hin_und_zurueck() {
        let ordner = std::env::temp_dir().join(format!("ecad-programm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let pfad = ordner.join("neu").join("einstellungen.json");
        // Erster Start: noch keine Datei
        assert!(Programm::laden(&pfad).unwrap().is_none());
        let p = Programm {
            stufe: Stufe::Einsteiger,
            module: Module {
                haus: true,
                schrank: false,
                platine: false,
            },
            aussehen: Aussehen::default(),
        };
        p.speichern(&pfad).unwrap();
        assert_eq!(Programm::laden(&pfad).unwrap(), Some(p));
        // Kaputte Datei: Fehler statt Absturz
        std::fs::write(&pfad, "kein json").unwrap();
        assert!(Programm::laden(&pfad).is_err());
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn falsche_dateien_werden_abgelehnt() {
        let gut = Programm::default().als_text();
        let fremd = gut.replace(EINSTELLUNGEN_KENNUNG, "elektrocad");
        assert!(matches!(
            Programm::aus_text(&fremd),
            Err(LadeFehler::FalschesFormat(_))
        ));
        let neuer = gut.replace("\"version\": 1", "\"version\": 99");
        assert!(matches!(
            Programm::aus_text(&neuer),
            Err(LadeFehler::ZuNeu(99))
        ));
    }

    #[test]
    fn alle_module_aus_gibt_es_nicht() {
        let text = Programm::default().als_text().replace("true", "false");
        assert_eq!(Programm::aus_text(&text).unwrap().module, Module::ALLE_AN);
    }
}
