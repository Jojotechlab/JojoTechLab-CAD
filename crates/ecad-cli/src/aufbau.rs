//! Befehle für den Schrank-Aufbau: Übersicht und automatisch platzieren.

use std::path::Path;

use ecad_core::Projekt;
use modul_schrank::aufbau;
use serde_json::{Value, json};

/// Platten mit Schienen-Belegung und Geräten, dazu die Befunde.
pub fn bericht(projekt: &Projekt) -> (String, Value) {
    let mut text = String::new();
    let mut platten = Vec::new();
    if projekt.platten.is_empty() {
        text.push_str("Noch keine Montageplatte. Anlegen mit: ecad aufbau-auto <plan.json>\n");
    }
    for p in &projekt.platten {
        text.push_str(&format!(
            "{} ({} × {} mm)\n",
            p.name,
            p.breite.als_mm(),
            p.hoehe.als_mm()
        ));
        let belegung = aufbau::belegung(p);
        for (i, (belegt, laenge)) in belegung.iter().enumerate() {
            let auf: Vec<&str> = p
                .geraete
                .iter()
                .filter(|e| p.schiene_von(e) == Some(i))
                .map(|e| e.kennzeichen.as_str())
                .collect();
            text.push_str(&format!(
                "  Schiene {}: {belegt:.0} von {laenge:.0} mm belegt: {}\n",
                i + 1,
                auf.join(" ")
            ));
        }
        platten.push(json!({
            "name": p.name,
            "breite_mm": p.breite.als_mm(),
            "hoehe_mm": p.hoehe.als_mm(),
            "geraete": p.geraete.iter().map(|e| json!({
                "kennzeichen": e.kennzeichen,
                "x_mm": e.position.x.als_mm(), "y_mm": e.position.y.als_mm(),
                "breite_mm": e.breite.als_mm(), "hoehe_mm": e.hoehe.als_mm(),
                "schiene": p.schiene_von(e).map(|i| i + 1),
            })).collect::<Vec<_>>(),
            "belegung": belegung.iter().map(|(b, l)| json!({"belegt_mm": b, "laenge_mm": l})).collect::<Vec<_>>(),
        }));
    }
    let befunde = aufbau::pruefen(projekt);
    for (warnung, t) in &befunde {
        text.push_str(&format!(
            "{} {t}\n",
            if *warnung { "Warnung" } else { "Hinweis" }
        ));
    }
    (text, json!({ "platten": platten }))
}

/// Fehlende Geräte automatisch setzen. Ohne Platte wird eine Standard-Platte
/// (Breite × Höhe in mm, sonst 600 × 800) angelegt.
pub fn automatisch(pfad: &Path, masse: Option<(i64, i64)>, probe: bool) -> Result<String, String> {
    let mut projekt = ecad_format::laden(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let mut text = String::new();
    if projekt.platten.is_empty() {
        let (b, h) = masse.unwrap_or((600, 800));
        projekt
            .platten
            .push(aufbau::standard_platte("Platte 1", b, h));
        text.push_str(&format!("Montageplatte {b} × {h} mm angelegt.\n"));
    }
    let (gesetzt, ohne) = aufbau::automatisch_platzieren(&mut projekt, 0);
    text.push_str(&format!("{gesetzt} Geräte gesetzt"));
    if ohne > 0 {
        text.push_str(&format!(", {ohne} passen nicht mehr (größere Platte?)"));
    }
    if probe {
        text.push_str(" (nur Probe, nichts gespeichert)");
    } else {
        ecad_format::speichern(&projekt, pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    }
    text.push_str(".\n");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatisch_und_bericht() {
        let o = std::env::temp_dir().join(format!("ecad-aufbau-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        let d = o.join("plan.json");
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_schrank::beispiel_blatt(&mut p).unwrap();
        assert!(bericht(&p).0.contains("Noch keine Montageplatte"));
        ecad_format::speichern(&p, &d).unwrap();
        let t = automatisch(&d, None, false).unwrap();
        assert!(t.contains("600 × 800"), "{t}");
        let p = ecad_format::laden(&d).unwrap();
        let (text, wert) = bericht(&p);
        assert!(text.contains("Schiene 1:"), "{text}");
        assert!(!wert["platten"][0]["geraete"].as_array().unwrap().is_empty());
        assert!(automatisch(&d, None, true).unwrap().starts_with("0 Geräte"));
    }
}
