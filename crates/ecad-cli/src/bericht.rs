//! Berichte über das ganze Projekt: Inhaltsverzeichnis und Gesamtbericht (Markdown).

use std::collections::BTreeSet;

use ecad_core::Projekt;
use serde_json::{Value, json};

use crate::pruefen::{self, Stufe};

/// Inhaltsverzeichnis: ein Blatt pro Zeile mit Anzahl Geräte und Leitungen.
pub fn inhalt(projekt: &Projekt) -> (String, Value) {
    let mut text = format!(
        "{:<5} {:<22} {:>7} {:>9}  Beschreibung\n",
        "Blatt", "Name", "Geräte", "Leitungen"
    );
    let mut zeilen = Vec::new();
    for (i, b) in projekt.blaetter.iter().enumerate() {
        // Geräte ohne Anschluss zählen, Unterbrechungspunkte sind keine Geräte
        let geraete: BTreeSet<&str> = b
            .bauteile
            .iter()
            .filter(|t| !projekt.ist_unterbrechung(t))
            .map(|t| t.kennzeichen.split(':').next().unwrap_or(""))
            .collect();
        let beschreibung = b.beschreibung.lines().next().unwrap_or("");
        text.push_str(&format!(
            "{:<5} {:<22} {:>7} {:>9}  {}\n",
            i + 1,
            b.name,
            geraete.len(),
            b.leitungen.len(),
            beschreibung
        ));
        zeilen.push(json!({
            "blatt": i + 1, "name": b.name, "beschreibung": b.beschreibung,
            "geraete": geraete.len(), "leitungen": b.leitungen.len(),
        }));
    }
    (text, json!({ "blaetter": zeilen }))
}

/// Befunde als Text, Fehler zuerst.
fn pruefung_text(projekt: &Projekt) -> String {
    let befunde = pruefen::pruefen(projekt);
    if befunde.is_empty() {
        return "Keine Befunde.\n".into();
    }
    let mut t = String::new();
    for b in befunde {
        let stufe = match b.stufe {
            Stufe::Fehler => "FEHLER ",
            Stufe::Warnung => "Warnung",
            Stufe::Hinweis => "Hinweis",
        };
        let ort = b.blatt.map(|n| format!("Blatt {n}: ")).unwrap_or_default();
        t.push_str(&format!("{stufe}  {ort}{}\n", b.text));
    }
    t
}

/// Gesamtbericht als Markdown: alle Listen des Projekts in einer Datei.
pub fn gesamt(projekt: &Projekt) -> String {
    let mut md = format!("# Projektbericht: {}\n\n", projekt.name);
    let sf = &projekt.schriftfeld;
    for (name, wert) in [
        ("Titel", &sf.titel),
        ("Dokumentenart", &sf.dokumentenart),
        ("Erstellt durch", &sf.erstellt_durch),
    ] {
        if !wert.is_empty() {
            md.push_str(&format!("- {name}: {wert}\n"));
        }
    }
    md.push_str(&format!(
        "- Blätter: {}\n- Erstellt mit JojoTechLab CAD {}\n\n",
        projekt.blaetter.len(),
        ecad_core::VERSION
    ));
    let mut teile = vec![
        ("Inhaltsverzeichnis", inhalt(projekt).0),
        ("Prüfung", pruefung_text(projekt)),
        ("Betriebsmittel", crate::schrank::betriebsmittel(projekt).0),
        ("Stückliste", crate::berichte::stueckliste(projekt).0),
        ("Klemmenplan", crate::schrank::klemmenplan(projekt).0),
        ("Kabelplan", crate::schrank::kabelplan(projekt).0),
        ("Verdrahtungsliste", crate::schrank::verdrahtung(projekt).0),
        ("Querverweise", crate::querverweise::bericht(projekt).0),
        ("Schrank-Aufbau", crate::aufbau::bericht(projekt).0),
    ];
    // Nur mit Hausinstallation
    if !modul_haus::verknuepfung::uebersicht(projekt).is_empty() {
        let text = crate::haus::verknuepfung(projekt).0;
        teile.push(("Grundriss und Stromlaufplan", text));
    }
    for (i, (titel, inhalt)) in teile.iter().enumerate() {
        md.push_str(&format!("## {}. {titel}\n\n", i + 1));
        if inhalt.trim().is_empty() {
            md.push_str("(leer)\n\n");
        } else {
            md.push_str(&format!("```text\n{}\n```\n\n", inhalt.trim_end()));
        }
    }
    md.push_str(
        "---\nHinweis: JojoTechLab CAD ist ein Hilfsmittel. Pläne für Anlagen und \
         Schaltschränke muss eine Elektrofachkraft prüfen.\n",
    );
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inhalt_und_gesamtbericht() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        modul_schrank::beispiel_blatt(&mut p).unwrap();
        let (text, wert) = inhalt(&p);
        assert_eq!(wert["blaetter"].as_array().unwrap().len(), p.blaetter.len());
        assert!(text.contains("Motor Steuerung"), "{text}");
        let md = gesamt(&p);
        assert!(md.starts_with("# Projektbericht"));
        for titel in [
            "## 1. Inhaltsverzeichnis",
            "## 2. Prüfung",
            "## 9. Schrank-Aufbau",
        ] {
            assert!(md.contains(titel), "{titel} fehlt");
        }
        assert!(md.contains("Elektrofachkraft"));
        assert!(!md.contains("## 10."), "ohne Hausinstallation");
        modul_haus::beispiel_blatt(&mut p).unwrap();
        assert!(gesamt(&p).contains("## 10. Grundriss und Stromlaufplan"));
    }
}
