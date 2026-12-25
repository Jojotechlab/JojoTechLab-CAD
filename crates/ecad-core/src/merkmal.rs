//! Technische Daten eines Artikels, z. B. "Bemessungsstrom 16 A".

use serde::{Deserialize, Serialize};

/// Ein technisches Merkmal aus einem Hersteller-Katalog.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Merkmal {
    pub name: String,
    pub wert: String,
    /// z. B. "A" ("" = ohne)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub einheit: String,
}

impl Merkmal {
    /// Wert mit Einheit, z. B. "16 A".
    pub fn wert_text(&self) -> String {
        format!("{} {}", self.wert, self.einheit).trim().to_string()
    }
}
