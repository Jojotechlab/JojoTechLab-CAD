//! Befehle für Querverweise: Übersicht und Hand-Einträge zurücksetzen.

use std::path::Path;

use ecad_core::Projekt;
use modul_schrank::querverweise::{self, Stand};
use serde_json::{Value, json};

/// Alle Querverweise (Kontakte, Unterbrechungen, Schienen) mit Stand.
pub fn bericht(projekt: &Projekt) -> (String, Value) {
    let liste = querverweise::uebersicht(projekt);
    let mut text = format!(
        "{:<7} {:<15} {:<10} {:<10} {:<10} Stand\n",
        "Ort", "Art", "Name", "Angezeigt", "Auto"
    );
    let mut zeilen = Vec::new();
    for q in &liste {
        text.push_str(&format!(
            "{:<7} {:<15} {:<10} {:<10} {:<10} {}\n",
            q.ort,
            q.art.name(),
            q.name,
            q.angezeigt,
            q.auto,
            q.stand.name()
        ));
        zeilen.push(json!({
            "blatt": q.blatt, "ort": q.ort, "art": q.art.name(), "name": q.name,
            "angezeigt": q.angezeigt, "auto": q.auto, "hand": q.hand, "stand": q.stand.name(),
        }));
    }
    let abweichend = liste
        .iter()
        .filter(|q| q.stand == Stand::Abweichend)
        .count();
    if abweichend > 0 {
        text.push_str(&format!(
            "{abweichend} Hand-Einträge weichen ab: `ecad querverweise-zuruecksetzen` setzt sie auf automatisch.\n"
        ));
    }
    for (b, t) in querverweise::pruefen(projekt) {
        text.push_str(&format!("Blatt {b}: {t}\n"));
    }
    (text, json!({ "querverweise": zeilen }))
}

/// Hand-Einträge löschen: abweichende, mit `alle` auch gleiche und "-".
pub fn zuruecksetzen(pfad: &Path, alle: bool, probe: bool) -> Result<String, String> {
    let mut projekt = ecad_format::laden(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let n = querverweise::zuruecksetzen(&mut projekt, alle);
    if !probe && n > 0 {
        ecad_format::speichern(&projekt, pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    }
    Ok(format!(
        "{n} Querverweise auf automatisch gesetzt{}.\n",
        if probe {
            " (nur Probe, nichts gespeichert)"
        } else {
            ""
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bericht_und_zuruecksetzen() {
        let o = std::env::temp_dir().join(format!("ecad-qv-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        let d = o.join("plan.json");
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_schrank::beispiel_blatt(&mut p).unwrap();
        // Ersten Kontakt mit Spule falsch von Hand beschriften
        let k = querverweise::uebersicht(&p)
            .into_iter()
            .find(|q| q.art == querverweise::VerweisArt::Kontakt)
            .unwrap();
        p.querverweis_setzen(k.id, Some("9.J9".into())).unwrap();
        ecad_format::speichern(&p, &d).unwrap();
        let (text, wert) = bericht(&p);
        assert!(text.contains("weicht ab"), "{text}");
        assert!(wert["querverweise"].as_array().unwrap().len() > 3);
        assert!(zuruecksetzen(&d, false, true).unwrap().starts_with("1 "));
        assert!(zuruecksetzen(&d, false, false).unwrap().starts_with("1 "));
        assert!(zuruecksetzen(&d, false, false).unwrap().starts_with("0 "));
    }
}
