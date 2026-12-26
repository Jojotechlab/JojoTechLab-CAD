//! Befehle für die Hausinstallation: Grundriss und Stromlaufplan verknüpfen.

use std::path::Path;

use ecad_core::Projekt;
use modul_haus::verknuepfung::{self, Platz, Stand};
use serde_json::{Value, json};

use crate::aendern::{laden, probe_text, speichern};

/// Welches Gerät steht in welchem Plan, was fehlt noch?
pub fn verknuepfung(projekt: &Projekt) -> (String, Value) {
    let liste = verknuepfung::uebersicht(projekt);
    let orte = |p: &[Platz]| p.iter().map(|p| p.ort.clone()).collect::<Vec<_>>();
    let geraete: Vec<Value> = liste
        .iter()
        .map(|g| {
            json!({
                "kennzeichen": g.kennzeichen,
                "art": g.art,
                "raum": g.raum,
                "stromkreis": g.stromkreis,
                "grundriss": orte(&g.grundriss),
                "stromlaufplan": orte(&g.stromlaufplan),
                "stand": g.stand.name(),
                "hinweise": g.hinweise,
            })
        })
        .collect();
    let anzahl = |s: Stand| liste.iter().filter(|g| g.stand == s).count();
    let wert = json!({
        "verknuepft": anzahl(Stand::Verknuepft),
        "fehlt_im_stromlaufplan": anzahl(Stand::FehltImStromlaufplan),
        "fehlt_im_grundriss": anzahl(Stand::FehltImGrundriss),
        "geraete": geraete,
    });
    (verknuepfung::als_text(projekt), wert)
}

/// Was nur im Grundriss steht, auf ein neues Blatt im Stromlaufplan setzen.
pub fn stromlaufplan_auto(pfad: &Path, probe: bool) -> Result<String, String> {
    let mut projekt = laden(pfad)?;
    let blaetter =
        modul_haus::entwurf::fehlende_einsetzen(&mut projekt).map_err(|e| e.to_string())?;
    if blaetter.is_empty() {
        return Ok("Im Stromlaufplan fehlt nichts, nichts geändert\n".into());
    }
    speichern(&projekt, pfad, probe)?;
    let mut text = String::new();
    for b in blaetter.iter().filter_map(|b| projekt.blatt(*b)) {
        let namen: Vec<&str> = b.bauteile.iter().map(|t| t.kennzeichen.as_str()).collect();
        text.push_str(&format!(
            "+ Blatt {} \"{}\": {}\n",
            projekt.blatt_nummer(b.id).unwrap_or(0),
            b.name,
            namen.join(", ")
        ));
    }
    text.push_str(&format!(
        "Leitungen fehlen noch: Welcher Schalter welche Leuchte schaltet, steht nicht im \
         Grundriss{}\n",
        probe_text(probe)
    ));
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verknuepfung_und_entwurf() {
        let ordner = std::env::temp_dir().join(format!("ecad-cli-haus-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let datei = ordner.join("plan.json");
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_haus::beispiel_blatt(&mut p).unwrap();
        speichern(&p, &datei, false).unwrap();
        let (_, wert) = verknuepfung(&p);
        assert_eq!(
            (&wert["verknuepft"], &wert["fehlt_im_stromlaufplan"]),
            (&json!(0), &json!(5))
        );
        // Probe ändert nichts, danach ist alles verknüpft
        let text = stromlaufplan_auto(&datei, true).unwrap();
        assert!(text.contains("nur Probe"), "{text}");
        assert_eq!(laden(&datei).unwrap(), p);
        let text = stromlaufplan_auto(&datei, false).unwrap();
        assert!(
            text.contains("+ Blatt 5 \"Stromlaufplan Haus\": -UV1-F1, -S3"),
            "{text}"
        );
        let p = laden(&datei).unwrap();
        let (text, wert) = verknuepfung(&p);
        assert!(text.contains("5 verknüpft"), "{text}");
        assert_eq!(wert["geraete"][0]["stand"], "verknüpft");
        assert_eq!(wert["geraete"][0]["grundriss"].as_array().unwrap().len(), 1);
        let nochmal = stromlaufplan_auto(&datei, false).unwrap();
        assert!(nochmal.contains("fehlt nichts"), "{nochmal}");
        let _ = std::fs::remove_dir_all(&ordner);
    }
}
