//! Plan-Datei als JSON lesen und (geprüft) schreiben.

use crate::werkzeuge::Ergebnis;

/// Datei als Text lesen. Vorher prüfen, ob es ein Plan ist.
pub fn lesen(pfad: &str) -> Ergebnis {
    match std::fs::read_to_string(pfad) {
        Ok(t) => match ecad_format::aus_text(&t) {
            Ok(_) => Ergebnis::ok(t),
            Err(e) => Ergebnis::fehler(format!("Fehler: {pfad} ist kein gültiger Plan: {e}")),
        },
        Err(e) => Ergebnis::fehler(format!("Fehler: {pfad}: {e}")),
    }
}

/// Plan schreiben. Nur wenn der Text ein gültiger Plan ist.
/// Gespeichert wird sauber formatiert (wie `ecad formatieren`).
pub fn schreiben(pfad: &str, inhalt: &str) -> Ergebnis {
    let projekt = match ecad_format::aus_text(inhalt) {
        Ok(p) => p,
        Err(e) => {
            return Ergebnis::fehler(format!(
                "Fehler: kein gültiger Plan, nichts gespeichert: {e}"
            ));
        }
    };
    match ecad_format::speichern(&projekt, pfad) {
        Ok(()) => Ergebnis::ok(format!(
            "Gespeichert: {pfad} ({} Blätter). Tipp: danach plan_pruefen aufrufen.",
            projekt.blaetter.len()
        )),
        Err(e) => Ergebnis::fehler(format!("Fehler: {pfad}: {e}")),
    }
}
