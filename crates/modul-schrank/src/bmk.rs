//! Betriebsmittelkennzeichen (BMK) nach IEC 81346.
//!
//! Aufbau eines Kennzeichens (alle Teile sind freiwillig, aber mindestens eins):
//!
//! ```text
//!   =A1   +S2   -K1   :13
//!   │     │     │     └─ Anschluss
//!   │     │     └─ Produkt (Gerät):  Kennbuchstabe + Nummer
//!   │     └─ Ort (Schrank, Feld, Raum)
//!   └─ Funktion / Anlage
//! ```
//!
//! Jeder Teil darf mehrstufig sein, z. B. `=A1=M2` oder `-A1-K3`.
//! Klemmen schreiben wir als `-X1:5` (Leiste -X1, Klemme 5).
//!
//! Die Kennbuchstaben (Hauptklassen) sind nach IEC 81346-2 eingeteilt.
//! Die Texte hier sind eigene Kurzbeschreibungen.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use ecad_core::{Id, Projekt};

/// Ein zerlegtes Kennzeichen.
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash, PartialOrd, Ord)]
pub struct Bmk {
    /// Funktion / Anlage ("=") – Stufen ohne Vorzeichen, z. B. ["A1"]
    pub anlage: Vec<String>,
    /// Ort ("+"), z. B. ["S2"]
    pub ort: Vec<String>,
    /// Produkt ("-"), z. B. ["K1"]
    pub produkt: Vec<String>,
    /// Anschluss (":"), z. B. "13". Bei Klemmen die Klemmennummer.
    pub anschluss: Option<String>,
}

/// Warum ein Kennzeichen nicht passt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BmkFehler {
    Leer,
    /// Muss mit "=", "+" oder "-" beginnen.
    OhneVorzeichen,
    /// Ein Teil ist leer, z. B. "-K1-" oder "=+S1".
    TeilLeer,
    /// Erlaubt sind Buchstaben, Ziffern und ".".
    Zeichen(char),
    /// Reihenfolge muss "=", dann "+", dann "-" sein.
    Reihenfolge,
}

impl fmt::Display for BmkFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BmkFehler::Leer => write!(f, "Kennzeichen ist leer"),
            BmkFehler::OhneVorzeichen => {
                write!(f, "muss mit = (Anlage), + (Ort) oder - (Gerät) beginnen")
            }
            BmkFehler::TeilLeer => write!(f, "ein Teil ist leer (z. B. \"-\" ohne Namen)"),
            BmkFehler::Zeichen(c) => write!(f, "Zeichen \"{c}\" ist nicht erlaubt"),
            BmkFehler::Reihenfolge => write!(f, "Reihenfolge muss = dann + dann - sein"),
        }
    }
}

impl std::error::Error for BmkFehler {}

impl Bmk {
    /// Text zerlegen, z. B. "=A1+S2-K1:13".
    pub fn zerlegen(text: &str) -> Result<Bmk, BmkFehler> {
        let text = text.trim();
        if text.is_empty() {
            return Err(BmkFehler::Leer);
        }
        // Anschluss abtrennen (alles nach dem ersten ":")
        let (haupt, anschluss) = match text.split_once(':') {
            Some((_, "")) => return Err(BmkFehler::TeilLeer),
            Some((h, a)) => (h, Some(a.to_string())),
            None => (text, None),
        };
        let mut bmk = Bmk {
            anschluss,
            ..Bmk::default()
        };
        let mut stufe = 0; // 0 = Anlage, 1 = Ort, 2 = Produkt
        let mut zeichen = haupt.chars().peekable();
        if !matches!(zeichen.peek(), Some('=' | '+' | '-')) {
            return Err(BmkFehler::OhneVorzeichen);
        }
        while let Some(vz) = zeichen.next() {
            let neue_stufe = match vz {
                '=' => 0,
                '+' => 1,
                '-' => 2,
                c => return Err(BmkFehler::Zeichen(c)),
            };
            if neue_stufe < stufe {
                return Err(BmkFehler::Reihenfolge);
            }
            stufe = neue_stufe;
            let mut name = String::new();
            while let Some(&c) = zeichen.peek() {
                if matches!(c, '=' | '+' | '-') {
                    break;
                }
                if !(c.is_alphanumeric() || c == '.' || c == '_') {
                    return Err(BmkFehler::Zeichen(c));
                }
                name.push(c);
                zeichen.next();
            }
            if name.is_empty() {
                return Err(BmkFehler::TeilLeer);
            }
            match stufe {
                0 => bmk.anlage.push(name),
                1 => bmk.ort.push(name),
                _ => bmk.produkt.push(name),
            }
        }
        Ok(bmk)
    }

    /// Kennzeichen ohne Anschluss, z. B. "-X1" bei "-X1:5".
    pub fn ohne_anschluss(&self) -> Bmk {
        Bmk {
            anschluss: None,
            ..self.clone()
        }
    }

    /// Letzte Produkt-Stufe aufteilen: "K12" → ("K", Some(12)), "UV" → ("UV", None).
    pub fn geraet(&self) -> Option<(String, Option<u32>)> {
        let letzte = self.produkt.last()?;
        let buchstaben: String = letzte.chars().take_while(|c| c.is_alphabetic()).collect();
        let rest = &letzte[buchstaben.len()..];
        let nummer = if rest.is_empty() {
            None
        } else {
            Some(rest.parse::<u32>().ok()?)
        };
        Some((buchstaben, nummer))
    }

    /// Hauptklasse = erster Buchstabe der letzten Produkt-Stufe (groß).
    pub fn hauptklasse(&self) -> Option<char> {
        self.produkt
            .last()?
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_uppercase())
    }

    /// Gleiches Kennzeichen mit neuer Nummer in der letzten Produkt-Stufe.
    pub fn mit_nummer(&self, nummer: u32) -> Bmk {
        let mut neu = self.clone();
        if let Some((buchstaben, _)) = self.geraet()
            && let Some(letzte) = neu.produkt.last_mut()
        {
            *letzte = format!("{buchstaben}{nummer}");
        }
        neu
    }
}

impl fmt::Display for Bmk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for a in &self.anlage {
            write!(f, "={a}")?;
        }
        for o in &self.ort {
            write!(f, "+{o}")?;
        }
        for p in &self.produkt {
            write!(f, "-{p}")?;
        }
        if let Some(a) = &self.anschluss {
            write!(f, ":{a}")?;
        }
        Ok(())
    }
}

/// Hauptklassen nach IEC 81346-2: (Buchstabe, Aufgabe, Beispiele).
pub const KENNBUCHSTABEN: [(char, &str, &str); 18] = [
    ('A', "mehrere Aufgaben", "Baugruppe, Steuergerät"),
    ('B', "Signal erfassen", "Sensor, Grenztaster, Messwandler"),
    ('C', "speichern", "Kondensator, Akku, Speicher"),
    ('E', "Energie abgeben", "Leuchte, Heizung"),
    ('F', "schützen", "Sicherung, LS, RCD, Überspannungsschutz"),
    ('G', "Energie erzeugen", "Netzteil, Generator, Batterie"),
    ('H', "Stoff erzeugen", "Filter, Mischer"),
    (
        'K',
        "Signale verarbeiten",
        "Hilfsschütz, Relais, SPS, Zeitrelais",
    ),
    ('M', "antreiben", "Motor, Stellantrieb"),
    ('P', "Information zeigen", "Meldeleuchte, Anzeige, Hupe"),
    (
        'Q',
        "Energie schalten",
        "Leistungsschütz, Motorschutz, Hauptschalter",
    ),
    ('R', "begrenzen", "Widerstand, Diode, Drossel"),
    ('S', "Handbetätigung", "Taster, Schalter, Not-Halt"),
    ('T', "umwandeln", "Transformator, Frequenzumrichter"),
    ('U', "halten", "Montageplatte, Hutschiene, Verteiler"),
    ('V', "Stoff bearbeiten", "Ventil, Pumpe"),
    ('W', "leiten", "Kabel, Leitung, Sammelschiene"),
    ('X', "verbinden", "Klemme, Stecker, Steckdose"),
];

/// Beschreibung einer Hauptklasse, z. B. 'K' → "Signale verarbeiten".
pub fn kennbuchstabe(c: char) -> Option<(&'static str, &'static str)> {
    let c = c.to_ascii_uppercase();
    KENNBUCHSTABEN
        .iter()
        .find(|(b, _, _)| *b == c)
        .map(|(_, aufgabe, beispiele)| (*aufgabe, *beispiele))
}

/// Ein Hinweis zu einem Kennzeichen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BmkBefund {
    /// Blattnummer ab 1
    pub blatt: usize,
    pub bauteil: Id,
    pub kennzeichen: String,
    /// true = Kennzeichen ist falsch geschrieben (Warnung), sonst Hinweis
    pub warnung: bool,
    pub text: String,
}

/// Alle Kennzeichen im Projekt prüfen: Schreibweise und Kennbuchstabe.
/// Nur eine Hilfe, keine Normprüfung.
pub fn pruefen(projekt: &Projekt) -> Vec<BmkBefund> {
    let mut befunde = Vec::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        // Unterbrechungspunkte haben Namen, keine BMK
        for teil in blatt
            .bauteile
            .iter()
            .filter(|t| !projekt.ist_unterbrechung(t))
        {
            let befund = |warnung, text: String| BmkBefund {
                blatt: i + 1,
                bauteil: teil.id,
                kennzeichen: teil.kennzeichen.clone(),
                warnung,
                text,
            };
            match Bmk::zerlegen(&teil.kennzeichen) {
                Err(e) => befunde.push(befund(
                    true,
                    format!("Kennzeichen \"{}\": {e}", teil.kennzeichen),
                )),
                Ok(bmk) => {
                    if let Some(c) = bmk.hauptklasse()
                        && kennbuchstabe(c).is_none()
                    {
                        befunde.push(befund(
                            false,
                            format!(
                                "Kennzeichen {}: Kennbuchstabe \"{c}\" ist keine Hauptklasse nach IEC 81346-2",
                                teil.kennzeichen
                            ),
                        ));
                    }
                }
            }
        }
    }
    befunde
}

/// Eine Zeile der Betriebsmittel-Übersicht (ein Gerät, alle Teile zusammen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Geraet {
    /// Kennzeichen ohne Anschluss, z. B. "-K1" oder "-X1"
    pub kennzeichen: String,
    /// Aufgabe laut Kennbuchstabe, z. B. "Signale verarbeiten" ("" = unbekannt)
    pub aufgabe: String,
    /// Wie viele Teile (Spule, Kontakte, Klemmen …)
    pub teile: usize,
    /// Blattnummern, auf denen das Gerät vorkommt
    pub blaetter: Vec<usize>,
    /// Symbole der Teile (ohne Doppelte)
    pub symbole: Vec<String>,
    /// Kennbuchstabe, den die Symbole vorschlagen, wenn er anders ist
    pub vorschlag: Option<String>,
}

/// Alle Geräte des Projekts, sortiert nach Kennzeichen (natürlich: -K2 vor -K10).
pub fn uebersicht(projekt: &Projekt) -> Vec<Geraet> {
    let mut geraete: BTreeMap<(Bmk, String), Geraet> = BTreeMap::new();
    for (i, blatt) in projekt.blaetter.iter().enumerate() {
        for teil in blatt
            .bauteile
            .iter()
            .filter(|t| !projekt.ist_unterbrechung(t))
        {
            let (bmk, text) = match Bmk::zerlegen(&teil.kennzeichen) {
                Ok(b) => {
                    let b = b.ohne_anschluss();
                    let t = b.to_string();
                    (b, t)
                }
                Err(_) => (Bmk::default(), teil.kennzeichen.clone()),
            };
            let schluessel = (sortier_bmk(&bmk), text.clone());
            let g = geraete.entry(schluessel).or_insert_with(|| Geraet {
                kennzeichen: text,
                aufgabe: bmk
                    .hauptklasse()
                    .and_then(kennbuchstabe)
                    .map(|(a, _)| a.to_string())
                    .unwrap_or_default(),
                teile: 0,
                blaetter: Vec::new(),
                symbole: Vec::new(),
                vorschlag: None,
            });
            g.teile += 1;
            if !g.blaetter.contains(&(i + 1)) {
                g.blaetter.push(i + 1);
            }
            if !g.symbole.contains(&teil.symbol) {
                g.symbole.push(teil.symbol.clone());
            }
            // Vorschlag nur bei "ganzen" Geräten (Kontakte/Klemmen gehören zum Gerät)
            if let Some(s) = projekt.symbole.get(&teil.symbol)
                && !s.art.ist_kontakt()
                && s.art != ecad_core::SymbolArt::Klemme
                && !s.kennbuchstabe.is_empty()
                && bmk.geraet().map(|(b, _)| b) != Some(s.kennbuchstabe.clone())
            {
                g.vorschlag = Some(s.kennbuchstabe.clone());
            }
        }
    }
    geraete.into_values().collect()
}

/// Sortierschlüssel: Zahlen in den Stufen nach Wert ("K2" vor "K10").
fn sortier_bmk(bmk: &Bmk) -> Bmk {
    let fuellen = |s: &String| {
        let buchstaben: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
        let rest = &s[buchstaben.len()..];
        match rest.parse::<u64>() {
            Ok(n) => format!("{buchstaben}{n:010}"),
            Err(_) => s.clone(),
        }
    };
    Bmk {
        anlage: bmk.anlage.iter().map(fuellen).collect(),
        ort: bmk.ort.iter().map(fuellen).collect(),
        produkt: bmk.produkt.iter().map(fuellen).collect(),
        anschluss: None,
    }
}

mod nummerieren;
pub use nummerieren::*;

#[cfg(test)]
mod tests;
