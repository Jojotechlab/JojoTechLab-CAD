//! Stromkreise der Hausinstallation (z. B. "F1 Wohnzimmer, B16, NYM-J 3×1,5").
//!
//! Sicherheitsrelevant: Schutzorgan, Querschnitt und RCD müssen zusammenpassen.
//! Das Programm prüft nur grob (Etappe H4). Prüfen muss eine Elektrofachkraft.

use serde::{Deserialize, Serialize};

/// Ein Stromkreis im Verteiler.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stromkreis {
    /// Kurzname, z. B. "F1" (eindeutig im Projekt)
    pub name: String,
    /// Wofür, z. B. "Wohnzimmer Steckdosen"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bezeichnung: String,
    /// Schutzorgan, z. B. "B16"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub schutz: String,
    /// Fehlerstrom-Schutzschalter, z. B. "-Q1 30 mA" ("" = keiner)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rcd: String,
    /// Leitung, z. B. "NYM-J 3×1,5"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub leitung: String,
    /// Raum, z. B. "Wohnzimmer"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub raum: String,
}

impl Stromkreis {
    /// Neuer Stromkreis nur mit Name und Bezeichnung.
    pub fn neu(name: impl Into<String>, bezeichnung: impl Into<String>) -> Stromkreis {
        Stromkreis {
            name: name.into(),
            bezeichnung: bezeichnung.into(),
            ..Stromkreis::default()
        }
    }
}
