//! Ausgabe auf Englisch: Texte im Blattbild ersetzen. Der Plan selbst bleibt deutsch.
//!
//! Reihenfolge: eigene Übersetzung im Projekt, dann die eingebaute Wortliste.

use std::collections::{BTreeMap, BTreeSet};

use crate::blattbild::{Blattbild, Element};

/// Eingebaute Wortliste (ganze Texte).
const WOERTER: [(&str, &str); 57] = [
    ("Abteilung", "Department"),
    ("Anlage", "Plant"),
    ("Aus", "Off"),
    ("Ausgabedatum", "Issue date"),
    ("Ausgeblendet", "Hidden"),
    ("Bearbeiter", "Author"),
    ("Beleuchtung", "Lighting"),
    ("Benennung", "Name"),
    ("Blatt", "Sheet"),
    ("Datum", "Date"),
    ("Dokumentenart", "Document type"),
    ("Dreieckschütz", "Delta contactor"),
    ("Ein", "On"),
    ("Einspeisung", "Supply"),
    ("Endschalter", "Limit switch"),
    ("Erstellt durch", "Created by"),
    ("Firma", "Company"),
    ("Genehmigt von", "Approved by"),
    ("Geprüft", "Checked"),
    ("Hauptschalter", "Main switch"),
    ("Hauptstrom", "Power circuit"),
    ("Heizung", "Heating"),
    ("Hupe", "Horn"),
    ("Klemmen", "Terminals"),
    ("Klemmenplan", "Terminal diagram"),
    ("Kunde", "Customer"),
    ("Küche", "Kitchen"),
    ("Licht", "Light"),
    ("Links", "Left"),
    ("Maßstab", "Scale"),
    ("Meldeleuchte", "Indicator light"),
    ("Motor", "Motor"),
    ("Motor Hauptstrom", "Motor power circuit"),
    ("Motor Steuerung", "Motor control circuit"),
    ("Motorschutz", "Motor protection"),
    ("Netzschütz", "Line contactor"),
    ("Netzteil", "Power supply"),
    ("Not-Halt", "Emergency stop"),
    ("Projekt", "Project"),
    ("Pumpe", "Pump"),
    ("Rechts", "Right"),
    ("Reserve", "Spare"),
    ("Sachnummer", "Part number"),
    ("Schaltplan", "Circuit diagram"),
    ("Schaltschrank", "Control cabinet"),
    ("Schütz", "Contactor"),
    ("Sicherung", "Fuse"),
    ("Steckdose", "Socket"),
    ("Sternschütz", "Star contactor"),
    ("Steuerung", "Control circuit"),
    ("Stromlaufplan", "Circuit diagram"),
    ("Störung", "Fault"),
    ("Taster", "Push button"),
    ("Titel", "Title"),
    ("Umschaltzeit", "Changeover time"),
    ("Verriegelung", "Interlock"),
    ("Wohnzimmer", "Living room"),
];

/// Vorschlag aus der eingebauten Wortliste.
pub fn vorschlag(text: &str) -> Option<&'static str> {
    let t = text.trim().trim_end_matches(':');
    let treffer = WOERTER.binary_search_by(|(d, _)| (*d).cmp(t)).ok()?;
    Some(WOERTER[treffer].1)
}

fn uebersetzt(text: &str, eigene: &BTreeMap<String, String>) -> Option<String> {
    if let Some(e) = eigene.get(text).filter(|e| !e.trim().is_empty()) {
        return Some(e.clone());
    }
    let punkt = if text.trim_end().ends_with(':') {
        ":"
    } else {
        ""
    };
    vorschlag(text).map(|e| format!("{e}{punkt}"))
}

/// Alle Texte in den Bildern übersetzen. Unbekanntes bleibt deutsch.
pub fn bilder_uebersetzen(bilder: &mut [Blattbild], eigene: &BTreeMap<String, String>) {
    for e in bilder.iter_mut().flat_map(|b| &mut b.elemente) {
        if let Element::Text { text, .. } = e
            && let Some(neu) = uebersetzt(text, eigene)
        {
            *text = neu;
        }
    }
}

/// Texte, die man übersetzen könnte: Wörter, keine Kennzeichen, Nummern oder Adressen.
pub fn texte(bilder: &[Blattbild]) -> Vec<String> {
    let wort = |t: &str| {
        !t.starts_with(['-', '=', '+'])
            && t.split(|c: char| !c.is_alphabetic())
                .any(|w| w.chars().count() >= 3)
    };
    let alle: BTreeSet<&str> = bilder
        .iter()
        .flat_map(|b| &b.elemente)
        .filter_map(|e| match e {
            Element::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .filter(|t| wort(t))
        .collect();
    alle.into_iter().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wortliste_ist_sortiert() {
        assert!(WOERTER.is_sorted_by(|a, b| a.0 < b.0));
        assert_eq!(vorschlag("Taster"), Some("Push button"));
        assert_eq!(vorschlag("Firma:"), Some("Company"));
        assert_eq!(vorschlag("Quatsch"), None);
    }

    #[test]
    fn eigene_gehen_vor() {
        let text = |t: &str| {
            crate::blattbild::text(
                (0.0, 0.0),
                t,
                3.0,
                (0, 0, 0),
                crate::blattbild::Waagerecht::Links,
                crate::blattbild::Senkrecht::Mitte,
            )
        };
        let elemente: Vec<Element> = ["Schütz", "-K1", "Motor Pumpe", "Titel:"]
            .into_iter()
            .flat_map(text)
            .collect();
        let mut bilder = vec![Blattbild {
            name: "1".into(),
            breite_mm: 1.0,
            hoehe_mm: 1.0,
            elemente,
        }];
        assert_eq!(texte(&bilder), ["Motor Pumpe", "Schütz", "Titel:"]);
        let eigene = BTreeMap::from([("Schütz".to_string(), "Relay".to_string())]);
        bilder_uebersetzen(&mut bilder, &eigene);
        assert_eq!(texte(&bilder), ["Motor Pumpe", "Relay", "Title:"]);
    }
}
