//! Wofür ein Symbol steht: Spule, Kontakt, Klemme …

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Wofür ein Symbol steht. Wichtig für Kontaktspiegel und Klemmenplan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolArt {
    #[default]
    Allgemein,
    /// Spule eines Schützes/Relais (A1/A2)
    Spule,
    /// Schließer-Kontakt(e). Pins paarweise: 13/14, 1/2 3/4 5/6 …
    Schliesser,
    /// Öffner-Kontakt(e). Pins paarweise: 21/22 …
    Oeffner,
    /// Wechsler-Kontakt(e). Pins zu dritt: gemeinsamer Anschluss, Öffner, Schließer:
    /// 11/12/14, 21/22/24 …
    Wechsler,
    /// Reihenklemme. Kennzeichen "Leiste:Nummer", z. B. "-X2:1"
    Klemme,
    /// Unterbrechungspunkt: die Leitung geht an anderer Stelle weiter.
    /// Gleicher Name (Kennzeichen) = gleiche Verbindung, auch über Blätter.
    /// Mehrere Teile mit gleichem Namen sind erlaubt.
    Unterbrechung,
}

impl SymbolArt {
    pub const ALLE: [SymbolArt; 7] = [
        SymbolArt::Allgemein,
        SymbolArt::Spule,
        SymbolArt::Schliesser,
        SymbolArt::Oeffner,
        SymbolArt::Wechsler,
        SymbolArt::Klemme,
        SymbolArt::Unterbrechung,
    ];

    /// Deutscher Name für Oberfläche und Berichte.
    pub fn name(self) -> &'static str {
        match self {
            SymbolArt::Allgemein => "Allgemein",
            SymbolArt::Spule => "Spule",
            SymbolArt::Schliesser => "Schließer",
            SymbolArt::Oeffner => "Öffner",
            SymbolArt::Wechsler => "Wechsler",
            SymbolArt::Klemme => "Klemme",
            SymbolArt::Unterbrechung => "Unterbrechung",
        }
    }

    pub fn ist_kontakt(self) -> bool {
        use SymbolArt::*;
        matches!(self, Schliesser | Oeffner | Wechsler)
    }

    /// Buchstabe im Kontaktspiegel: S, Ö oder W.
    pub fn kurz(self) -> &'static str {
        match self {
            SymbolArt::Oeffner => "Ö",
            SymbolArt::Wechsler => "W",
            _ => "S",
        }
    }

    /// So viele Anschlüsse hat ein einzelner Kontakt: "13/14" oder "11/12/14".
    pub fn pins_je_kontakt(self) -> usize {
        if self == SymbolArt::Wechsler { 3 } else { 2 }
    }

    fn ist_allgemein(&self) -> bool {
        *self == SymbolArt::Allgemein
    }
}

/// So steht die Art in der Datei. Der Wechsler ist neu: Programme bis 1.0.0-beta.1
/// würden den ganzen Plan ablehnen, wenn sie eine Art nicht kennen. Darum steht er
/// als allgemeines Symbol mit Zusatz `"wechsler": true` da. Alte Programme zeigen
/// das Symbol dann ganz normal, nur der Kontaktspiegel fehlt dort.
pub(super) mod im_plan {
    use super::*;

    #[derive(Serialize, Deserialize)]
    struct ImPlan {
        #[serde(default, skip_serializing_if = "SymbolArt::ist_allgemein")]
        art: SymbolArt,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        wechsler: bool,
    }

    pub fn serialize<S: Serializer>(art: &SymbolArt, s: S) -> Result<S::Ok, S::Error> {
        let wechsler = *art == SymbolArt::Wechsler;
        let art = if wechsler { SymbolArt::Allgemein } else { *art };
        ImPlan { art, wechsler }.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<SymbolArt, D::Error> {
        let plan = ImPlan::deserialize(d)?;
        Ok(if plan.wechsler {
            SymbolArt::Wechsler
        } else {
            plan.art
        })
    }
}
