//! `stapel`: mehrere Änderungen an einem Plan, alle oder keine.
//!
//! ```text
//! Plan sichern ─▶ Schritt 1 ─▶ Schritt 2 ─▶ … ─▶ prüfen ─▶ fertig
//!                    │ Fehler      │ Fehler
//!                    └──────┬──────┘
//!                     Sicherung zurückschreiben
//! ```

use serde_json::Value;

use crate::katalog::{self, Art};
use crate::pfade::Pfade;
use crate::werkzeuge::{Ergebnis, datei, ecad, schalter, text, texte};

/// Höchstens so viele Schritte auf einmal.
pub const MAX_SCHRITTE: usize = 100;

pub fn ausfuehren(args: &Value, pfade: &Pfade) -> Result<Ergebnis, String> {
    let pfad = datei(args, "datei", pfade)?;
    crate::sperre::pruefen(&pfad)?;
    let probe = schalter(args, "probe");
    let schritte = args
        .get("schritte")
        .and_then(Value::as_array)
        .ok_or("Angabe \"schritte\" fehlt (Liste)")?;
    if schritte.is_empty() {
        return Err("\"schritte\" ist leer".into());
    }
    if schritte.len() > MAX_SCHRITTE {
        return Err(format!("höchstens {MAX_SCHRITTE} Schritte auf einmal"));
    }
    // Erst alle Schritte prüfen, dann erst etwas ändern
    let mut aufrufe = Vec::new();
    for (i, s) in schritte.iter().enumerate() {
        let nr = i + 1;
        let name = text(s, "befehl").map_err(|e| format!("Schritt {nr}: {e}"))?;
        let b = katalog::finden(name)
            .filter(|b| b.art == Art::Aendern)
            .ok_or_else(|| {
                format!(
                    "Schritt {nr}: \"{name}\" ist keine Änderung (siehe befehle_finden \"ändern\")"
                )
            })?;
        let angaben = texte(s, "angaben").map_err(|e| format!("Schritt {nr}: {e}"))?;
        let a = katalog::argumente(b, Some(pfad.clone()), &angaben, false)
            .map_err(|e| format!("Schritt {nr}: {e}"))?;
        aufrufe.push(a);
    }
    // Sicherung im Speicher
    let sicherung = std::fs::read(&pfad).map_err(|e| format!("{pfad}: {e}"))?;
    let zurueck = || ecad_format::sicher_schreiben(&pfad, &sicherung);

    let mut bericht = String::new();
    for (i, a) in aufrufe.iter().enumerate() {
        let e = ecad(a);
        bericht.push_str(&format!(
            "── Schritt {}: {}\n{}\n",
            i + 1,
            a[0],
            e.text.trim_end()
        ));
        if e.fehler {
            let wieder = match zurueck() {
                Ok(()) => "Plan wurde wiederhergestellt, nichts geändert.".to_string(),
                Err(f) => format!("ACHTUNG: Wiederherstellen fehlgeschlagen: {f}"),
            };
            return Ok(Ergebnis::fehler(format!(
                "{bericht}\nSchritt {} ging schief. {wieder}",
                i + 1
            )));
        }
    }
    let pruef = ecad(&["pruefen".into(), pfad.clone()]);
    bericht.push_str(&format!("── Prüfung\n{}\n", pruef.text.trim_end()));
    if probe {
        zurueck().map_err(|e| format!("Probe: Wiederherstellen fehlgeschlagen: {e}"))?;
        bericht.push_str("\nProbe: Plan unverändert gelassen.\n");
    } else {
        bericht.push_str(&format!("\nAlle {} Schritte gespeichert.\n", aufrufe.len()));
    }
    Ok(Ergebnis::ok(bericht))
}
