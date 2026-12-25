//! Makros (.ecadmakro): eigene Teilschaltungen zum Wiederverwenden.
//!
//! Derselbe Text liegt beim Kopieren in der Zwischenablage. So geht Einfügen
//! auch zwischen zwei Programmfenstern.

use std::path::{Path, PathBuf};

use ecad_core::Teilplan;
use serde::{Deserialize, Serialize};

use crate::vorlage::{dateiname, vorlagen_ordner};
use crate::{LadeFehler, sicher_schreiben};

/// Kennung am Dateianfang.
pub const MAKRO_KENNUNG: &str = "elektrocad-makro";
pub const MAKRO_VERSION: u32 = 1;
pub const MAKRO_ENDUNG: &str = "ecadmakro";

/// Eine Teilschaltung mit Namen.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Makro {
    #[serde(default)]
    pub name: String,
    pub teil: Teilplan,
}

#[derive(Serialize, Deserialize)]
struct Huelle {
    format: String,
    version: u32,
    makro: Makro,
}

impl Makro {
    pub fn als_text(&self) -> String {
        let h = Huelle {
            format: MAKRO_KENNUNG.into(),
            version: MAKRO_VERSION,
            makro: self.clone(),
        };
        let mut t = serde_json::to_string_pretty(&h).expect("Makro ist immer als JSON darstellbar");
        t.push('\n');
        t
    }

    pub fn aus_text(text: &str) -> Result<Makro, LadeFehler> {
        let h: Huelle = serde_json::from_str(text)?;
        if h.format != MAKRO_KENNUNG {
            return Err(LadeFehler::FalschesFormat(h.format));
        }
        if h.version > MAKRO_VERSION {
            return Err(LadeFehler::ZuNeu(h.version));
        }
        Ok(h.makro)
    }

    /// Hier würde das Makro in `ordner` liegen.
    pub fn pfad_in(&self, ordner: &Path) -> PathBuf {
        ordner.join(format!("{}.{MAKRO_ENDUNG}", dateiname(&self.name)))
    }

    pub fn speichern_in(&self, ordner: &Path) -> Result<PathBuf, LadeFehler> {
        std::fs::create_dir_all(ordner)?;
        let pfad = self.pfad_in(ordner);
        sicher_schreiben(&pfad, self.als_text())?;
        Ok(pfad)
    }
}

/// Ordner für Makros, neben dem Vorlagen-Ordner.
pub fn makro_ordner() -> Option<PathBuf> {
    vorlagen_ordner().map(|o| o.with_file_name("makros"))
}

/// Alle lesbaren Makros, sortiert nach Name.
pub fn makros_auflisten(ordner: &Path) -> Vec<(Makro, PathBuf)> {
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return Vec::new();
    };
    let mut liste: Vec<(Makro, PathBuf)> = eintraege
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == MAKRO_ENDUNG))
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            Makro::aus_text(&text).ok().map(|m| (m, p))
        })
        .collect();
    liste.sort_by_key(|(m, _)| m.name.to_lowercase());
    liste
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hin_und_zurueck() {
        let ordner = std::env::temp_dir().join(format!("ecad-makro-{}", std::process::id()));
        let m = Makro {
            name: "Mein Makro".into(),
            teil: Teilplan::default(),
        };
        m.speichern_in(&ordner).unwrap();
        let liste = makros_auflisten(&ordner);
        assert_eq!(liste.len(), 1);
        assert_eq!(liste[0].0, m);
        assert!(Makro::aus_text("irgendein Text").is_err());
        std::fs::remove_dir_all(&ordner).unwrap();
    }
}
