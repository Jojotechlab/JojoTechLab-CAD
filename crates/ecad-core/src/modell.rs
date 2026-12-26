//! Datenmodell: Projekt, Blatt, Symbol, Pin, Bauteil, Leitung.
//!
//! Aufbau:
//! - Ein `Projekt` hat eine Symbol-Sammlung und mehrere `Blatt`.
//! - Ein `Blatt` hat `Bauteil`e (gesetzte Symbole) und `Leitung`en.
//! - Ein `SymbolDef` beschreibt ein Symbol einmal (z. B. "Schließer"),
//!   ein `Bauteil` ist eine Verwendung davon (z. B. "-S1" auf Blatt 1).

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::formblatt::Formblatt;
use crate::geometrie::{Laenge, Lage, Punkt};
use crate::grafik::Form;
use crate::grundriss::Raum;
use crate::kabel::Kabel;
use crate::potenziale::{Potenzial, SCHIENEN_ABSTAND, Schiene, SchienenSatz};
use crate::rahmen::{Blattformat, Schriftfeld};
use crate::stromkreise::Stromkreis;
use crate::texte::Textfeld;

mod anschluesse;
mod ansichten;
mod bauteile;
mod blattformat;
mod fehler;
mod formblatt;
mod haus;
mod potenziale;
mod pruefen;
mod texte;
mod umbenennen;
mod verschieben;

pub use ansichten::{Umbenannt, geraet_von};
pub use fehler::Fehler;
pub use verschieben::Verschiebung;

/// Leitungsende nach `neu` ziehen, rechtwinklig und ohne überflüssige Knicke.
pub(crate) fn leitung_ende_ziehen(punkte: &[Punkt], neu: Punkt) -> Vec<Punkt> {
    bauteile::vereinfachen(&bauteile::ende_ziehen(punkte, neu))
}

/// Eindeutige Nummer eines Objekts im Projekt (Blatt, Bauteil, Leitung).
/// Wird nie wiederverwendet, auch nicht nach dem Löschen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Id(pub u64);

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Ein Anschluss eines Symbols. Position relativ zum Symbol-Ursprung.
/// Neue Felder haben Standardwerte: alte Dateien bleiben lesbar.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PinDef {
    /// Anschlussbezeichnung, z. B. "13", "A1", "L".
    pub nummer: String,
    /// Optionaler Name, z. B. "Spule +".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub position: Punkt,
    /// Elektrische Art (für die Prüfung von Verbindungen, ERC).
    #[serde(default, skip_serializing_if = "PinArt::ist_passiv")]
    pub art: PinArt,
    /// Nummer auf dem Blatt nicht anzeigen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nummer_aus: bool,
    /// Name auf dem Blatt neben dem Pin anzeigen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_zeigen: bool,
}

/// Elektrische Art eines Anschlusses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PinArt {
    /// Passiv (Kontakt, Widerstand, Klemme): Standard
    #[default]
    Passiv,
    Eingang,
    Ausgang,
    /// Ein- und Ausgang
    Bidirektional,
    /// Versorgung (z. B. +24 V, GND)
    Versorgung,
}

impl PinArt {
    pub const ALLE: [PinArt; 5] = [
        PinArt::Passiv,
        PinArt::Eingang,
        PinArt::Ausgang,
        PinArt::Bidirektional,
        PinArt::Versorgung,
    ];

    fn ist_passiv(&self) -> bool {
        *self == PinArt::Passiv
    }

    /// Kurzer deutscher Name für die Oberfläche.
    pub fn name(self) -> &'static str {
        match self {
            PinArt::Passiv => "Passiv",
            PinArt::Eingang => "Eingang",
            PinArt::Ausgang => "Ausgang",
            PinArt::Bidirektional => "Ein/Aus",
            PinArt::Versorgung => "Versorgung",
        }
    }
}

/// Wofür ein Symbol steht. Wichtig für Kontaktspiegel und Klemmenplan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolArt {
    #[default]
    Allgemein,
    /// Spule eines Schützes/Relais (A1/A2)
    Spule,
    /// Schließer-Kontakt(e). Pins paarweise: 13/14, 1/2 3/4 5/6 …
    Schliesser,
    /// Öffner-Kontakt(e). Pins paarweise: 21/22 …
    Oeffner,
    /// Reihenklemme. Kennzeichen "Leiste:Nummer", z. B. "-X2:1"
    Klemme,
    /// Unterbrechungspunkt: die Leitung geht an anderer Stelle weiter.
    /// Gleicher Name (Kennzeichen) = gleiche Verbindung, auch über Blätter.
    /// Mehrere Teile mit gleichem Namen sind erlaubt.
    Unterbrechung,
}

impl SymbolArt {
    pub fn ist_kontakt(self) -> bool {
        matches!(self, SymbolArt::Schliesser | SymbolArt::Oeffner)
    }

    fn ist_allgemein(&self) -> bool {
        *self == SymbolArt::Allgemein
    }
}

/// Beschreibung eines Symbols (einmal pro Projekt).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolDef {
    /// Eindeutiger Name, z. B. "schliesser".
    pub name: String,
    /// Kennbuchstabe nach IEC 81346-2 als Vorschlag, z. B. "S" oder "Q".
    pub kennbuchstabe: String,
    /// Art (Spule, Kontakt, Klemme …). Fehlt in alten Dateien = Allgemein.
    #[serde(default, skip_serializing_if = "SymbolArt::ist_allgemein")]
    pub art: SymbolArt,
    pub pins: Vec<PinDef>,
    /// Zeichnung des Symbols. Leer = Kasten (Ersatzdarstellung).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grafik: Vec<Form>,
    /// Herkunft bei importierten Symbolen (z. B. aus KiCad). `None` = eigenes Symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quelle: Option<Quelle>,
    /// Pins, die im Bauteil fest verbunden sind (z. B. alle Klemmen einer
    /// Abzweigdose). Jede Gruppe = eine Liste von Pin-Nummern.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verbunden: Vec<Vec<String>>,
    /// Einpolig = Symbol für den Grundriss: ein Anschluss steht für die ganze
    /// Leitung. Das gleiche Gerät darf im Stromlaufplan noch einmal mehrpolig
    /// stehen (siehe `ansichten`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub einpolig: bool,
}

/// Woher ein Symbol stammt und unter welcher Lizenz es steht.
/// Wichtig, wenn man eine Bibliothek weitergibt (Namensnennung!).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quelle {
    /// z. B. "KiCad: Device/R.kicad_sym"
    pub herkunft: String,
    /// z. B. "CC-BY-SA-4.0 WITH KiCad-libraries-exception"
    pub lizenz: String,
}

impl SymbolDef {
    /// Pin nach Nummer suchen.
    pub fn pin(&self, nummer: &str) -> Option<&PinDef> {
        self.pins.iter().find(|p| p.nummer == nummer)
    }
}

/// Ein gesetztes Symbol auf einem Blatt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bauteil {
    pub id: Id,
    /// Betriebsmittelkennzeichen, z. B. "-Q1".
    pub kennzeichen: String,
    /// Name des `SymbolDef`.
    pub symbol: String,
    pub lage: Lage,
    /// Querverweis von Hand (z. B. am Kontakt "wo ist die Spule").
    /// `None` = automatisch, "-" = ausblenden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verweis: Option<String>,
    /// Echtes Teil aus der Bauteil-Datenbank (für die Stückliste).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artikel: Option<Artikel>,
    /// Stromkreis (Hausinstallation), z. B. "F1".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stromkreis: Option<String>,
    /// Eigene Anschlussnummern: Pin im Symbol → Nummer an diesem Bauteil,
    /// z. B. "13" → "23". Leer = alle wie im Symbol.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub anschluesse: std::collections::BTreeMap<String, String>,
    /// Funktion als Text, z. B. "Motor U1" oder "Taster Ein" (Klemmenplan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub funktion: Option<String>,
    /// Weitere Angaben, z. B. Typenschild ("strom" → "4,9") oder SPS-Byte.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub daten: BTreeMap<String, String>,
    /// Fotos und Datenblätter: Dateipfade, am besten neben dem Plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anhaenge: Vec<String>,
}

/// Bestell-Angaben eines Bauteils.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Artikel {
    pub bezeichnung: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hersteller: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub artikelnummer: String,
    /// Footprint für die Platine ("" = keiner, dann Standard-Vorschlag)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub footprint: String,
    /// Pin-Pad-Zuordnung, nur Abweichungen (siehe `pinbelegung`)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pinbelegung: BTreeMap<String, String>,
}

/// Eine Leitung als Linienzug (mindestens 2 Punkte).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leitung {
    pub id: Id,
    pub punkte: Vec<Punkt>,
    /// Verbindungsnummer (Schaltschrank), z. B. "7.3" ("" = keine)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nummer: String,
    /// Querschnitt in mm², z. B. "1,5" ("" = nicht angegeben)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub querschnitt: String,
    /// Aderfarbe als Kurzzeichen nach IEC 60757, z. B. "BK", "BU", "GNYE"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub farbe: String,
}

impl Leitung {
    /// Alle Teilstrecken der Leitung als (Start, Ende).
    pub fn strecken(&self) -> impl Iterator<Item = (Punkt, Punkt)> + '_ {
        self.punkte.windows(2).map(|w| (w[0], w[1]))
    }

    /// Anfangs- und Endpunkt.
    pub fn enden(&self) -> [Punkt; 2] {
        [self.punkte[0], self.punkte[self.punkte.len() - 1]]
    }
}

/// Eine Seite des Plans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blatt {
    pub id: Id,
    pub name: String,
    /// Längere Beschreibung (optional).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub beschreibung: String,
    /// Eigene Vorlage nur für dieses Blatt. `None` = Vorlage des Projekts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vorlage: Option<Blattformat>,
    /// Eigenes Formblatt nur für dieses Blatt (siehe `Projekt::formblatt_von`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formblatt: Option<Formblatt>,
    pub bauteile: Vec<Bauteil>,
    pub leitungen: Vec<Leitung>,
    /// Potenzialschienen (L1, N, 24V+, …) auf diesem Blatt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schienen: Vec<Schiene>,
    /// Räume (Grundriss, Modul Haus).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raeume: Vec<Raum>,
    /// Freie Texte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texte: Vec<Textfeld>,
    /// Maßstab 1:n für den Grundriss (z. B. 50). `None` = 1:1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub massstab: Option<u32>,
}

/// Jede Pin-Nummer darf in einem Symbol nur einmal vorkommen.
fn pins_eindeutig(symbol: &SymbolDef) -> Result<(), Fehler> {
    let mut gesehen = std::collections::BTreeSet::new();
    match symbol.pins.iter().find(|p| !gesehen.insert(&p.nummer)) {
        Some(p) => Err(Fehler::PinDoppelt {
            symbol: symbol.name.clone(),
            pin: p.nummer.clone(),
        }),
        None => Ok(()),
    }
}

/// Ein ganzes Projekt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projekt {
    pub name: String,
    /// Papierformat und Rahmen für alle Blätter.
    #[serde(default)]
    pub blattformat: Blattformat,
    /// Gezeichnetes Formblatt für alle Blätter. `None` = automatischer Rahmen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formblatt: Option<Formblatt>,
    /// Inhalte des Schriftfelds (Firma, Titel, Erstellt durch, …).
    #[serde(default)]
    pub schriftfeld: Schriftfeld,
    /// Eigene Variablen, z. B. "kunde" → "Muster GmbH". Im Text: {kunde}.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variablen: BTreeMap<String, String>,
    /// Potenziale (L1, N, PE, 24V+, …). Gleicher Name = gleiches Netz im ganzen Projekt.
    #[serde(default = "Potenzial::standard")]
    pub potenziale: Vec<Potenzial>,
    /// Symbole, sortiert nach Name (stabile Reihenfolge für Git).
    pub symbole: BTreeMap<String, SymbolDef>,
    pub blaetter: Vec<Blatt>,
    /// Stromkreise der Hausinstallation (F1, F2, …).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stromkreise: Vec<Stromkreis>,
    /// Kabel im Schaltschrank-Plan (-W1, -W2, …).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kabel: Vec<Kabel>,
    /// Schrank-Aufbau: Montageplatten mit Schienen, Kanälen, Geräten.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platten: Vec<crate::aufbau::Montageplatte>,
    /// Leiterplatte (Modul Platine). `None` = noch nicht angelegt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platine: Option<crate::platine::Platine>,
    /// Übersetzungen für die Ausgabe, z. B. "Motor Pumpe" → "Motor pump".
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub uebersetzungen: BTreeMap<String, String>,
    /// Nächste freie Id.
    pub naechste_id: u64,
}

impl Projekt {
    /// Leeres Projekt.
    pub fn neu(name: impl Into<String>) -> Projekt {
        Projekt {
            name: name.into(),
            // Neue Projekte: A4 quer (Wunsch Jojo, v1)
            blattformat: Blattformat::a4_quer(),
            formblatt: None,
            schriftfeld: Schriftfeld::default(),
            variablen: BTreeMap::new(),
            potenziale: Potenzial::standard(),
            symbole: BTreeMap::new(),
            blaetter: Vec::new(),
            stromkreise: Vec::new(),
            kabel: Vec::new(),
            platten: Vec::new(),
            platine: None,
            uebersetzungen: BTreeMap::new(),
            naechste_id: 1,
        }
    }

    fn neue_id(&mut self) -> Id {
        let id = Id(self.naechste_id);
        self.naechste_id += 1;
        id
    }

    /// Symbol zur Sammlung hinzufügen.
    pub fn symbol_hinzufuegen(&mut self, mut symbol: SymbolDef) -> Result<(), Fehler> {
        symbol.einpolig_nachtragen();
        if self.symbole.contains_key(&symbol.name) {
            return Err(Fehler::SymbolDoppelt(symbol.name));
        }
        pins_eindeutig(&symbol)?;
        self.symbole.insert(symbol.name.clone(), symbol);
        Ok(())
    }

    /// Vorhandenes Symbol ersetzen (z. B. nach dem Symbol-Editor).
    /// Gibt zurück, wie viele gesetzte Bauteile es benutzen.
    /// Würde der Plan dadurch widersprüchlich (z. B. zwei Teile von -K1 mit Pin 13),
    /// bleibt das alte Symbol. Sonst ließe sich die gespeicherte Datei nicht mehr laden.
    pub fn symbol_ersetzen(&mut self, mut symbol: SymbolDef) -> Result<usize, Fehler> {
        symbol.einpolig_nachtragen();
        if !self.symbole.contains_key(&symbol.name) {
            return Err(Fehler::SymbolUnbekannt(symbol.name));
        }
        pins_eindeutig(&symbol)?;
        let anzahl = self
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| t.symbol == symbol.name)
            .count();
        let vorher = self.doppelte_anschluesse();
        let name = symbol.name.clone();
        let alt = self.symbole.insert(name.clone(), symbol);
        // Nur NEUE Widersprüche zählen, alte kommen nicht von diesem Symbol
        let neu: Vec<String> = self
            .doppelte_anschluesse()
            .difference(&vorher)
            .map(|(k, _, pin)| format!("{k}:{pin}"))
            .collect();
        if !neu.is_empty() {
            if let Some(alt) = alt {
                self.symbole.insert(name.clone(), alt);
            }
            return Err(Fehler::SymbolPasstNicht {
                symbol: name,
                grund: neu.join(", "),
            });
        }
        Ok(anzahl)
    }

    /// Neues, leeres Blatt anlegen.
    pub fn blatt_anlegen(&mut self, name: impl Into<String>) -> Id {
        let id = self.neue_id();
        self.blaetter.push(Blatt {
            id,
            name: name.into(),
            beschreibung: String::new(),
            vorlage: None,
            formblatt: None,
            bauteile: Vec::new(),
            leitungen: Vec::new(),
            schienen: Vec::new(),
            raeume: Vec::new(),
            texte: Vec::new(),
            massstab: None,
        });
        id
    }

    /// Blattnummer (ab 1) = Reihenfolge im Projekt.
    pub fn blatt_nummer(&self, id: Id) -> Option<usize> {
        self.blaetter.iter().position(|b| b.id == id).map(|i| i + 1)
    }

    /// Nachbarblatt: `schritt` = +1 nächstes, -1 vorheriges. `None` am Anfang/Ende.
    pub fn nachbar_blatt(&self, id: Id, schritt: isize) -> Option<Id> {
        let i = self.blaetter.iter().position(|b| b.id == id)?;
        let ziel = i.checked_add_signed(schritt)?;
        self.blaetter.get(ziel).map(|b| b.id)
    }

    /// Blatt umbenennen.
    pub fn blatt_umbenennen(&mut self, id: Id, name: impl Into<String>) -> Result<(), Fehler> {
        self.blatt_mut(id)?.name = name.into();
        Ok(())
    }

    /// Blatt nach Id suchen.
    pub fn blatt(&self, id: Id) -> Option<&Blatt> {
        self.blaetter.iter().find(|b| b.id == id)
    }

    fn blatt_mut(&mut self, id: Id) -> Result<&mut Blatt, Fehler> {
        self.blaetter
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or(Fehler::BlattUnbekannt(id))
    }

    /// Bauteil (auf irgendeinem Blatt) zum Ändern holen.
    fn bauteil_mut(&mut self, id: Id) -> Result<&mut Bauteil, Fehler> {
        self.blaetter
            .iter_mut()
            .flat_map(|b| b.bauteile.iter_mut())
            .find(|t| t.id == id)
            .ok_or(Fehler::BauteilUnbekannt(id))
    }
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_aendern;
