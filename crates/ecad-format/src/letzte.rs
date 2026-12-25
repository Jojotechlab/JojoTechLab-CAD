//! Zuletzt geöffnete Projekte und Ordner für Projekt-Vorlagen.

use std::path::{Path, PathBuf};

use crate::{LadeFehler, sicher_schreiben};

/// So viele Dateien stehen im Menü.
pub const ANZAHL: usize = 5;

/// Datei mit der Liste: neben den Einstellungen.
pub fn listen_pfad(einstellungen: &Path) -> PathBuf {
    einstellungen.with_file_name("zuletzt.json")
}

/// Liste lesen. Fehlt die Datei oder ist sie kaputt: leer.
pub fn lesen(liste: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(liste)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Projekt nach vorn stellen und Liste speichern.
pub fn merken(liste: &Path, projekt: &Path) -> Result<Vec<PathBuf>, LadeFehler> {
    let projekt = std::path::absolute(projekt)?;
    let mut v = lesen(liste);
    v.retain(|p| *p != projekt);
    v.insert(0, projekt);
    v.truncate(ANZAHL);
    if let Some(ordner) = liste.parent() {
        std::fs::create_dir_all(ordner)?;
    }
    sicher_schreiben(liste, serde_json::to_string_pretty(&v)?)?;
    Ok(v)
}

/// Ordner für Projekt-Vorlagen (ganze Projekte als Startpunkt).
pub fn projektvorlagen_ordner() -> Option<PathBuf> {
    crate::vorlage::vorlagen_ordner().map(|o| o.with_file_name("projektvorlagen"))
}

/// Projekt-Vorlagen im Ordner, sortiert.
pub fn projektvorlagen(ordner: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(ordner)
        .map(|e| e.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    v.retain(|p| p.extension().is_some_and(|e| e == "json"));
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neueste_zuerst_ohne_doppelte() {
        let ordner = std::env::temp_dir().join(format!("ecad-letzte-{}", std::process::id()));
        let liste = ordner.join("zuletzt.json");
        assert!(lesen(&liste).is_empty());
        for n in ["a", "b", "c", "d", "e", "f", "c"] {
            merken(&liste, &ordner.join(n)).unwrap();
        }
        let namen: Vec<String> = lesen(&liste)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(namen, ["c", "f", "e", "d", "b"]);
        std::fs::remove_dir_all(&ordner).unwrap();
    }
}
