//! ETIM-Merkmale: Im Katalog stehen nur Nummern ("EF000227"), keine Namen.
//!
//! Die Namen stehen im ETIM-Klassenmodell, das hier nicht dabei ist. Deshalb gibt
//! es nur eine kleine eigene Liste mit wichtigen Zahlen-Merkmalen. Geprüft am
//! 2026-12-22 mit viewer.etim-international.com (Klassen EC000042 und EC000074).

/// (Nummer, Name, Einheit)
const MERKMALE: [(&str, &str, &str); 14] = [
    ("EF000227", "Bemessungsstrom", "A"),
    ("EF008618", "Polzahl", ""),
    ("EF001391", "Polzahl", ""),
    ("EF001435", "Bemessungsbetriebsspannung", "V"),
    ("EF027112", "Bemessungsspannung AC", "V"),
    ("EF027140", "Bemessungsspannung DC", "V"),
    ("EF027114", "Schaltvermögen Icn bei 230 V", "kA"),
    ("EF027115", "Schaltvermögen Icn bei 400 V", "kA"),
    ("EF005387", "Verlustleistung", "W"),
    ("EF002950", "Breite in Teilungseinheiten", ""),
    ("EF000218", "Einbautiefe", "mm"),
    ("EF005520", "Anzugsdrehmoment", "Nm"),
    ("EF007337", "Querschnitt eindrähtig", "mm²"),
    ("EF007343", "Querschnitt mehrdrähtig", "mm²"),
];

/// Name und Einheit zu einer Merkmal-Nummer.
pub(super) fn merkmal(nummer: &str) -> Option<(&'static str, &'static str)> {
    MERKMALE.iter().find(|m| m.0 == nummer).map(|m| (m.1, m.2))
}

/// Ist das eine ETIM-Nummer wie "EF000227" oder "EV000154"?
pub(super) fn ist_nummer(text: &str, art: &str) -> bool {
    text.strip_prefix(art)
        .is_some_and(|z| z.len() == 6 && z.bytes().all(|b| b.is_ascii_digit()))
}

/// ETIM-Klasse in einem Text finden, z. B. "EC000066".
pub(super) fn klasse(text: &str) -> Option<String> {
    let gross = text.trim().to_uppercase();
    gross
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|w| ist_nummer(w, "EC"))
        .map(str::to_string)
}
