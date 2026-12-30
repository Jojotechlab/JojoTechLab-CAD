//! Blätter kopieren, sortieren und löschen.

use std::path::Path;

use ecad_core::{Blatt, Id, Projekt};

use crate::aendern::{laden, probe_text, speichern};

/// Blatt nach Nummer (ab 1) oder Name.
fn finden(p: &Projekt, blatt: &str) -> Result<Id, String> {
    let gefunden = match blatt.trim().parse::<usize>() {
        Ok(nr) => p.blaetter.get(nr.wrapping_sub(1)),
        Err(_) => p.blaetter.iter().find(|b| b.name == blatt.trim()),
    };
    let b = gefunden.ok_or_else(|| format!("Blatt {blatt} gibt es nicht"))?;
    Ok(b.id)
}

/// Kopie direkt hinter dem Original. Geräte bekommen freie Kennzeichen.
pub fn kopieren(pfad: &Path, blatt: &str, probe: bool) -> Result<String, String> {
    let mut p = laden(pfad)?;
    let id = finden(&p, blatt)?;
    let kopie = p.blatt_kopieren(id).map_err(|e| e.to_string())?;
    let nr = p.blatt_nummer(kopie).unwrap_or(0);
    let neu = p.blatt(kopie).ok_or("Kopie fehlt")?;
    let mut geraete: Vec<&str> = neu
        .bauteile
        .iter()
        .map(|t| ecad_core::geraet_von(&t.kennzeichen))
        .collect();
    geraete.sort_unstable_by_key(|k| ecad_core::stueckliste::natuerlich(k));
    geraete.dedup();
    let text = format!(
        "Kopie ist Blatt {nr} \"{}\"{}\nGeräte dort: {}\n",
        neu.name,
        probe_text(probe),
        if geraete.is_empty() {
            "keine".into()
        } else {
            geraete.join(", ")
        }
    );
    speichern(&p, pfad, probe)?;
    Ok(text)
}

/// Blatt an eine andere Stelle, `nummer` = neue Blattnummer (ab 1).
pub fn verschieben(pfad: &Path, blatt: &str, nummer: &str, probe: bool) -> Result<String, String> {
    let mut p = laden(pfad)?;
    let id = finden(&p, blatt)?;
    let ziel: usize = nummer
        .parse()
        .ok()
        .filter(|n| (1..=p.blaetter.len()).contains(n))
        .ok_or_else(|| format!("Neue Nummer {nummer}: erlaubt 1 bis {}", p.blaetter.len()))?;
    p.blatt_verschieben(id, ziel).map_err(|e| e.to_string())?;
    speichern(&p, pfad, probe)?;
    let mut text = format!("Neue Reihenfolge{}:\n", probe_text(probe));
    for (i, b) in p.blaetter.iter().enumerate() {
        text.push_str(&format!("  {}  {}\n", i + 1, b.name));
    }
    text.push_str("Verweise von Hand prüfen: ecad querverweise\n");
    Ok(text)
}

/// Blatt mit allem löschen. Das letzte Blatt bleibt.
pub fn loeschen(pfad: &Path, blatt: &str, probe: bool) -> Result<String, String> {
    let mut p = laden(pfad)?;
    let id = finden(&p, blatt)?;
    let nr = p.blatt_nummer(id).unwrap_or(0);
    let weg: Blatt = p.blatt_loeschen(id).map_err(|e| e.to_string())?;
    speichern(&p, pfad, probe)?;
    Ok(format!(
        "Blatt {nr} \"{}\" gelöscht: {} Bauteile, {} Leitungen{}\n",
        weg.name,
        weg.bauteile.len(),
        weg.leitungen.len(),
        probe_text(probe)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kopieren_verschieben_loeschen() {
        let o = std::env::temp_dir().join(format!("ecad-blaetter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(&o).unwrap();
        let datei = o.join("plan.json");
        crate::aendern::neu(&datei, false).unwrap();
        let namen = |d: &Path| -> Vec<String> {
            let p = laden(d).unwrap();
            p.blaetter.iter().map(|b| b.name.clone()).collect()
        };
        let start = namen(&datei);
        let text = kopieren(&datei, "2", false).unwrap();
        assert!(text.contains("Blatt 3") && text.contains("-K2"), "{text}");
        assert_eq!(namen(&datei).len(), start.len() + 1);
        // Nach Name oder Nummer
        let kopie = format!("{} (Kopie)", start[1]);
        let text = verschieben(&datei, &kopie, "1", false).unwrap();
        assert!(text.contains(&format!("1  {kopie}")), "{text}");
        assert!(verschieben(&datei, "1", "9", false).is_err());
        assert!(verschieben(&datei, "1", "0", false).is_err());
        assert!(loeschen(&datei, "gibt es nicht", false).is_err());
        loeschen(&datei, "1", false).unwrap();
        assert_eq!(namen(&datei), start);
        std::fs::remove_dir_all(&o).unwrap();
    }
}
