//! Variablen in Texten, z. B. im Schriftfeld: "Blatt {blatt} von {blaetter}".
//!
//! Feste Variablen liefert das Programm (Blattnummer, Datum, …).
//! Eigene Variablen legt der Nutzer im Projekt an, z. B. {kunde} = "Muster GmbH".
//! Unbekannte Variablen bleiben unverändert stehen, damit Tippfehler sichtbar sind.

use std::collections::BTreeMap;

/// Werte der festen Variablen für einen Text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kontext {
    pub blatt: usize,
    pub blaetter: usize,
    pub blattname: String,
    pub titel: String,
    pub projekt: String,
    pub massstab: String,
    /// Datum als Text, z. B. "18.12.2026".
    pub datum: String,
    /// Feld im Blattrahmen, z. B. "B3" (für Bauteile, später).
    pub feld: String,
    /// Texte aus dem Schriftfeld: "firma" → "Muster GmbH"
    pub schriftfeld: BTreeMap<&'static str, String>,
}

/// Feste Variablen mit kurzer Erklärung (für die Hilfe in der Oberfläche).
pub const FESTE_VARIABLEN: [(&str, &str); 15] = [
    ("blatt", "Blattnummer"),
    ("blaetter", "Anzahl Blätter"),
    ("blattname", "Name des Blatts"),
    ("titel", "Titel aus dem Schriftfeld"),
    ("projekt", "Projektname"),
    ("massstab", "Maßstab aus dem Schriftfeld"),
    ("datum", "heutiges Datum"),
    ("firma", "Schriftfeld: Firma"),
    ("sachnummer", "Schriftfeld: Sachnummer"),
    ("dokumentenart", "Schriftfeld: Dokumentenart"),
    ("erstellt_durch", "Schriftfeld: Erstellt durch"),
    ("ausgabedatum", "Schriftfeld: Ausgabedatum"),
    ("abteilung", "Schriftfeld: Abteilung"),
    ("genehmigt_von", "Schriftfeld: Genehmigt von"),
    ("feld", "Feld im Rahmen, z. B. B3"),
];

impl Kontext {
    fn fest(&self, name: &str) -> Option<String> {
        Some(match name {
            "blatt" => self.blatt.to_string(),
            "blaetter" => self.blaetter.to_string(),
            "blattname" => self.blattname.clone(),
            "titel" => self.titel.clone(),
            "projekt" => self.projekt.clone(),
            "massstab" => self.massstab.clone(),
            "datum" => self.datum.clone(),
            "feld" => self.feld.clone(),
            // Leeres Feld: eine eigene Variable mit dem Namen darf gewinnen
            _ => {
                return self
                    .schriftfeld
                    .get(name)
                    .filter(|t| !t.is_empty())
                    .cloned();
            }
        })
    }
}

/// Alle {variablen} im Text ersetzen. Feste Variablen gehen vor eigenen.
/// Groß-/Kleinschreibung im Namen ist egal. Kein Ersetzen in Ersetzungen (keine Schleifen).
pub fn ersetzen(text: &str, kontext: &Kontext, eigene: &BTreeMap<String, String>) -> String {
    let mut aus = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        aus.push_str(&rest[..start]);
        let nach = &rest[start + 1..];
        match nach.find('}') {
            Some(ende) => {
                let name = nach[..ende].trim().to_lowercase();
                let wert = kontext.fest(&name).or_else(|| {
                    eigene
                        .iter()
                        .find(|(k, _)| k.to_lowercase() == name)
                        .map(|(_, v)| v.clone())
                });
                let wert = wert.or_else(|| kontext.schriftfeld.get(name.as_str()).cloned());
                match wert {
                    Some(w) => aus.push_str(&w),
                    None => aus.push_str(&rest[start..start + ende + 2]), // unbekannt: stehen lassen
                }
                rest = &nach[ende + 1..];
            }
            None => {
                aus.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    aus.push_str(rest);
    aus
}

/// Heutiges Datum als "TT.MM.JJJJ" (UTC, ohne Zusatz-Bibliothek).
pub fn heute() -> String {
    let sekunden = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    datum_aus_tagen((sekunden / 86_400) as i64)
}

/// Tage seit 1.1.1970 → "TT.MM.JJJJ" (Verfahren nach H. Hinnant, "civil_from_days").
pub fn datum_aus_tagen(tage: i64) -> String {
    let z = tage + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let tag = doy - (153 * mp + 2) / 5 + 1;
    let monat = if mp < 10 { mp + 3 } else { mp - 9 };
    let jahr = yoe + era * 400 + i64::from(monat <= 2);
    format!("{tag:02}.{monat:02}.{jahr}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kontext() -> Kontext {
        Kontext {
            blatt: 2,
            blaetter: 9,
            blattname: "Steuerung".into(),
            titel: "Wendeschaltung".into(),
            datum: "18.12.2026".into(),
            ..Default::default()
        }
    }

    #[test]
    fn feste_variablen() {
        let k = kontext();
        let leer = BTreeMap::new();
        assert_eq!(
            ersetzen("Blatt {blatt} von {blaetter}", &k, &leer),
            "Blatt 2 von 9"
        );
        assert_eq!(
            ersetzen("{blattname} / {DATUM}", &k, &leer),
            "Steuerung / 18.12.2026"
        );
    }

    #[test]
    fn eigene_variablen_und_unbekannte() {
        let k = kontext();
        let mut eigene = BTreeMap::new();
        eigene.insert("Kunde".to_string(), "Muster GmbH".to_string());
        eigene.insert("blatt".to_string(), "darf nicht gewinnen".to_string());
        eigene.insert("schleife".to_string(), "{schleife}".to_string());
        assert_eq!(ersetzen("Für {kunde}", &k, &eigene), "Für Muster GmbH");
        assert_eq!(ersetzen("{blatt}", &k, &eigene), "2"); // fest geht vor
        assert_eq!(
            ersetzen("{gibtsnicht} bleibt", &k, &eigene),
            "{gibtsnicht} bleibt"
        );
        assert_eq!(ersetzen("{schleife}", &k, &eigene), "{schleife}"); // keine Endlosschleife
        assert_eq!(ersetzen("offen {blatt", &k, &eigene), "offen {blatt");
        assert_eq!(
            ersetzen("Umlaut {blattname} ä", &k, &eigene),
            "Umlaut Steuerung ä"
        );
    }

    #[test]
    fn datum_berechnen() {
        assert_eq!(datum_aus_tagen(0), "01.01.1970");
        assert_eq!(datum_aus_tagen(20_805), "18.12.2026");
        assert_eq!(datum_aus_tagen(11_016), "29.02.2000"); // Schaltjahr
        assert_eq!(heute().len(), 10);
    }
}
