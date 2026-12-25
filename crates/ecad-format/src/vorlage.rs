//! Vorlagen-Dateien (.ecadvorlage): Blattformat, Formblatt und Schriftfeld-Texte zum Wiederverwenden.
//!
//! Vorlagen liegen in einem Vorlagen-Ordner und stehen in allen Projekten zur Auswahl.

use std::path::{Path, PathBuf};

use ecad_core::{Blattformat, Formblatt, Schriftfeld};
use serde::{Deserialize, Serialize};

use crate::{LadeFehler, ordner};

/// Kennung am Dateianfang.
pub const VORLAGE_KENNUNG: &str = "elektrocad-vorlage";
/// Version des Vorlagen-Formats.
pub const VORLAGE_VERSION: u32 = 1;
/// Dateiendung.
pub const VORLAGE_ENDUNG: &str = "ecadvorlage";

/// Inhalt einer Vorlagen-Datei.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VorlagenDatei {
    pub name: String,
    pub blattformat: Blattformat,
    #[serde(default)]
    pub schriftfeld: Schriftfeld,
    /// Gezeichnetes Formblatt mit Logo. `None` = automatischer Rahmen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formblatt: Option<Formblatt>,
}

#[derive(Serialize, Deserialize)]
struct Huelle {
    format: String,
    version: u32,
    vorlage: VorlagenDatei,
}

impl VorlagenDatei {
    /// Als JSON-Text.
    pub fn als_text(&self) -> String {
        let h = Huelle {
            format: VORLAGE_KENNUNG.into(),
            version: VORLAGE_VERSION,
            vorlage: self.clone(),
        };
        let mut t =
            serde_json::to_string_pretty(&h).expect("Vorlage ist immer als JSON darstellbar");
        t.push('\n');
        t
    }

    /// Aus JSON-Text lesen.
    pub fn aus_text(text: &str) -> Result<VorlagenDatei, LadeFehler> {
        let h: Huelle = serde_json::from_str(text)?;
        if h.format != VORLAGE_KENNUNG {
            return Err(LadeFehler::FalschesFormat(h.format));
        }
        if h.version > VORLAGE_VERSION {
            return Err(LadeFehler::ZuNeu(h.version));
        }
        Ok(h.vorlage)
    }

    /// In den Ordner speichern; Dateiname aus dem Namen. Gibt den Pfad zurück.
    pub fn speichern_in(&self, ordner: &Path) -> Result<PathBuf, LadeFehler> {
        std::fs::create_dir_all(ordner)?;
        let pfad = ordner.join(format!("{}.{VORLAGE_ENDUNG}", dateiname(&self.name)));
        std::fs::write(&pfad, self.als_text())?;
        Ok(pfad)
    }

    /// Aus einer Datei laden.
    pub fn laden(pfad: &Path) -> Result<VorlagenDatei, LadeFehler> {
        VorlagenDatei::aus_text(&std::fs::read_to_string(pfad)?)
    }
}

/// Sicherer Dateiname aus einem Vorlagennamen (Umlaute bleiben, Sonderzeichen → "_").
pub fn dateiname(name: &str) -> String {
    let n: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let n = n.trim_matches('.').trim().to_string();
    if n.is_empty() { "Vorlage".into() } else { n }
}

/// Standard-Ordner für Vorlagen.
/// Reihenfolge: ELEKTROCAD_VORLAGEN, dann je System:
/// Windows %APPDATA%\JojoTechLab CAD\Vorlagen,
/// macOS ~/Library/Application Support/JojoTechLab CAD/Vorlagen,
/// Linux $XDG_CONFIG_HOME/jojotechlab-cad/vorlagen bzw. ~/.config/jojotechlab-cad/vorlagen.
/// Alte Ordner mit dem Namen "ElektroCAD" gelten weiter (siehe `ordner`).
pub fn vorlagen_ordner() -> Option<PathBuf> {
    let env = |n: &str| {
        std::env::var_os(n)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(p) = env("ELEKTROCAD_VORLAGEN") {
        return Some(p);
    }
    if cfg!(windows) {
        return env("APPDATA").map(|p| ordner::NORMAL.in_ordner(&p).join("Vorlagen"));
    }
    if cfg!(target_os = "macos") {
        let basis = env("HOME")?.join("Library/Application Support");
        return Some(ordner::NORMAL.in_ordner(&basis).join("Vorlagen"));
    }
    env("XDG_CONFIG_HOME")
        .or_else(|| env("HOME").map(|h| h.join(".config")))
        .map(|p| ordner::LINUX.in_ordner(&p).join("vorlagen"))
}

/// Alle lesbaren Vorlagen im Ordner, sortiert nach Name. Kaputte Dateien werden übersprungen.
pub fn vorlagen_auflisten(ordner: &Path) -> Vec<(VorlagenDatei, PathBuf)> {
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return Vec::new();
    };
    let mut liste: Vec<_> = eintraege
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == VORLAGE_ENDUNG))
        .filter_map(|p| VorlagenDatei::laden(&p).ok().map(|v| (v, p)))
        .collect();
    liste.sort_by_key(|a| a.0.name.to_lowercase());
    liste
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_core::Papier;

    fn beispiel(name: &str) -> VorlagenDatei {
        VorlagenDatei {
            name: name.into(),
            blattformat: Blattformat::neu(Papier::A4, false, 6, 8).unwrap(),
            schriftfeld: Schriftfeld {
                firma: "Muster GmbH".into(),
                ..Default::default()
            },
            formblatt: None,
        }
    }

    #[test]
    fn text_hin_und_zurueck() {
        let v = beispiel("Haus A4");
        assert_eq!(VorlagenDatei::aus_text(&v.als_text()).unwrap(), v);
        assert!(!v.als_text().contains("formblatt"));
        let mit = VorlagenDatei {
            formblatt: Some(Formblatt::default()),
            ..v.clone()
        };
        assert_eq!(VorlagenDatei::aus_text(&mit.als_text()).unwrap(), mit);
        let fremd = r#"{"format":"elektrocad","version":1,"vorlage":{}}"#;
        assert!(matches!(
            VorlagenDatei::aus_text(fremd),
            Err(LadeFehler::FalschesFormat(_)) | Err(LadeFehler::Json(_))
        ));
    }

    #[test]
    fn ordner_speichern_und_auflisten() {
        let ordner = std::env::temp_dir().join(format!("ecad-vorlagen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        beispiel("Zweite").speichern_in(&ordner).unwrap();
        beispiel("Erste: A4/hoch").speichern_in(&ordner).unwrap();
        std::fs::write(ordner.join("kaputt.ecadvorlage"), "kein json").unwrap();
        std::fs::write(ordner.join("andere.txt"), "x").unwrap();
        let liste = vorlagen_auflisten(&ordner);
        std::fs::remove_dir_all(&ordner).unwrap();
        let namen: Vec<_> = liste.iter().map(|(v, _)| v.name.as_str()).collect();
        assert_eq!(namen, ["Erste: A4/hoch", "Zweite"]);
        assert!(liste[0].1.ends_with("Erste_ A4_hoch.ecadvorlage"));
    }

    #[test]
    fn sichere_dateinamen() {
        assert_eq!(
            dateiname("Schaltschrank A3 (Firma)"),
            "Schaltschrank A3 (Firma)"
        );
        assert_eq!(dateiname("a/b\\c:*?"), "a_b_c___");
        assert_eq!(dateiname("  "), "Vorlage");
        assert_eq!(dateiname(".."), "Vorlage");
        assert_eq!(dateiname("Küche"), "Küche");
    }
}
