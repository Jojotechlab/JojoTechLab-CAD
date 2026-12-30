//! Netze und Netzliste.
//!
//! Ein Netz = alle Pins und Leitungen, die elektrisch verbunden sind.
//!
//! Regeln (pro Blatt):
//! - Leitung und Pin sind verbunden, wenn ein **Ende** der Leitung genau auf dem Pin liegt.
//! - Zwei Leitungen sind verbunden, wenn ein Ende der einen auf der anderen liegt
//!   (Ecke an Ecke oder T-Abzweig).
//! - Zwei Leitungen, die sich nur **kreuzen**, sind nicht verbunden.
//! - Zwei Pins auf demselben Punkt sind direkt verbunden.
//! - Pins aus `SymbolDef::verbunden` sind im Bauteil fest verbunden (z. B. Abzweigdose).
//! - Leitungsende oder Pin auf einer Potenzialschiene: gehört zu deren Potenzial.
//! - Schienen mit gleichem Potenzial sind verbunden (auch über Blätter, siehe
//!   `potenzial_anschluesse`).
//! - Unterbrechungspunkte (`SymbolArt::Unterbrechung`) verbinden über ihren Namen:
//!   gleicher Name = verbunden, auch über Blätter. Heißt der Punkt wie ein Potenzial
//!   (z. B. "L1"), gehört er zu diesem Potenzial.
//! - Klemmen trennen hier das Netz (innen/außen), damit Klemmen- und Kabelplan
//!   beide Seiten kennen. Durchverbunden wird in `verbund`.

use std::collections::BTreeMap;

use crate::modell::{Bauteil, Blatt, Id, Projekt, SymbolArt, SymbolDef};
use crate::schnell::{SchnellMap, parallel};
use crate::verbund::{Verhaeltnis, verhaeltnis};

/// Ein Anschluss: Bauteil-Kennzeichen und Pin-Nummer, z. B. "-S1:13".
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Anschluss {
    pub kennzeichen: String,
    pub pin: String,
}

impl std::fmt::Display for Anschluss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.kennzeichen, self.pin)
    }
}

/// Ein Netz: verbundene Anschlüsse und die Leitungen dazwischen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Netz {
    /// Automatischer Name: N1, N2, … (stabil sortiert nach erstem Anschluss).
    pub name: String,
    /// Sortiert.
    pub anschluesse: Vec<Anschluss>,
    /// Sortiert.
    pub leitungen: Vec<Id>,
    /// Potenziale im Netz (über Schienen), sortiert. Mehr als eins: siehe `verbund`.
    pub potenziale: Vec<String>,
    /// Namen von Unterbrechungspunkten im Netz (kein Potenzial), sortiert.
    pub unterbrechungen: Vec<String>,
    /// Schienen im Netz, sortiert.
    pub schienen: Vec<Id>,
}

impl Netz {
    /// Lesbare Zeile, z. B. "N1: -S1:14, -P1:A".
    pub fn als_zeile(&self) -> String {
        zeile(&self.name, &self.anschluesse)
    }

    /// Potenziale und danach Unterbrechungspunkte: alles, was über Blätter verbindet.
    pub fn namen(&self) -> Vec<String> {
        let mut v = self.potenziale.clone();
        v.extend(self.unterbrechungen.iter().cloned());
        v
    }
}

/// "Name: Anschluss, Anschluss, …"
fn zeile(name: &str, anschluesse: &[Anschluss]) -> String {
    let mut text = format!("{name}: ");
    for (i, a) in anschluesse.iter().enumerate() {
        text.push_str(if i > 0 { ", " } else { "" });
        text.push_str(&a.kennzeichen);
        text.push(':');
        text.push_str(&a.pin);
    }
    text
}

/// Ergebnis für ein Blatt.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Netzliste {
    /// Netze mit mindestens zwei Anschlüssen oder mindestens einer Leitung.
    pub netze: Vec<Netz>,
    /// Pins ohne jede Verbindung (Hinweis für die spätere ERC-Prüfung).
    pub offene_pins: Vec<Anschluss>,
    /// Auch ohne Verbindung, aber in Ordnung: die freie Seite eines Wechslers
    /// (11-14 benutzt, 12 frei) und Pins mit `PinDef::darf_offen`.
    pub ungenutzt: Vec<Anschluss>,
}

impl Netzliste {
    /// Netz suchen, das einen bestimmten Anschluss enthält.
    pub fn netz_von(&self, kennzeichen: &str, pin: &str) -> Option<&Netz> {
        self.netze.iter().find(|n| {
            n.anschluesse
                .iter()
                .any(|a| a.kennzeichen == kennzeichen && a.pin == pin)
        })
    }

    /// Wie `netz_von`, aber für viele Fragen: (Kennzeichen, Pin) → Netz.
    pub fn nach_anschluss(&self) -> SchnellMap<(&str, &str), &Netz> {
        let anzahl = self.netze.iter().map(|n| n.anschluesse.len()).sum();
        let mut index = SchnellMap::with_capacity_and_hasher(anzahl, Default::default());
        for netz in &self.netze {
            for a in &netz.anschluesse {
                // wie `netz_von`: das erste Netz gewinnt
                index
                    .entry((a.kennzeichen.as_str(), a.pin.as_str()))
                    .or_insert(netz);
            }
        }
        index
    }

    /// Netz eines Potenzials (z. B. "L1") auf diesem Blatt.
    pub fn netz_von_potenzial(&self, potenzial: &str) -> Option<&Netz> {
        self.netze
            .iter()
            .find(|n| n.potenziale.iter().any(|p| p == potenzial))
    }

    /// Netze, die zwei verschiedene Potenziale verbinden (z. B. L1 und N).
    /// Sicherheitsrelevant: Das wäre ein Kurzschluss. Nur direkt auf diesem Blatt;
    /// über Klemmen und Blätter prüft `verbund::kurzschluesse`.
    pub fn kurzschluesse(&self) -> Vec<&Netz> {
        self.netze
            .iter()
            .filter(|n| {
                let p = &n.potenziale;
                p.iter().enumerate().any(|(i, a)| {
                    p[i + 1..]
                        .iter()
                        .any(|b| verhaeltnis(a, b) == Verhaeltnis::Kurzschluss)
                })
            })
            .collect()
    }

    /// Lesbarer Text, z. B. für die Kommandozeile oder für Claude.
    pub fn als_text(&self) -> String {
        let mut text = String::new();
        for netz in &self.netze {
            text.push_str(&netz.als_zeile());
            text.push('\n');
        }
        for netz in self.kurzschluesse() {
            text.push_str(&format!(
                "KURZSCHLUSS: {} verbindet {}\n",
                netz.name,
                netz.potenziale.join(" und ")
            ));
        }
        if let Some(zeile) = self.offene_zeile() {
            text.push_str(&zeile);
            text.push('\n');
        }
        text
    }

    /// Zeile mit allen offenen Pins, z. B. "offen: -S1:14". `None` = keine.
    pub fn offene_zeile(&self) -> Option<String> {
        (!self.offene_pins.is_empty()).then(|| zeile("offen", &self.offene_pins))
    }
}

/// Netze an den Klemmen eines Blatts: je Klemme das Bauteil und zu jedem Pin
/// (Reihenfolge wie im Symbol) die Nummer des Netzes in `liste.netze`.
/// Schneller als `nach_anschluss`, weil nur die Klemmen gemerkt werden.
pub(crate) fn klemmen_netze<'a>(
    projekt: &'a Projekt,
    blatt: &'a Blatt,
    liste: Option<&Netzliste>,
) -> Vec<(&'a Bauteil, &'a SymbolDef, Vec<Option<usize>>)> {
    let klemmen = || {
        blatt.bauteile.iter().filter_map(|t| {
            let s = projekt.symbole.get(&t.symbol)?;
            (s.art == SymbolArt::Klemme).then_some((t, s))
        })
    };
    let mut netz_von: SchnellMap<(&str, &str), Option<usize>> = klemmen()
        .flat_map(|(t, s)| {
            let pins = s.pins.iter();
            pins.map(move |p| ((t.kennzeichen.as_str(), t.pin_nummer(p)), None))
        })
        .collect();
    if netz_von.is_empty() {
        return Vec::new();
    }
    for (nr, n) in liste.into_iter().flat_map(|l| &l.netze).enumerate() {
        for a in &n.anschluesse {
            if let Some(netz) = netz_von.get_mut(&(a.kennzeichen.as_str(), a.pin.as_str())) {
                netz.get_or_insert(nr); // das erste Netz gewinnt
            }
        }
    }
    klemmen()
        .map(|(t, s)| {
            let netz = |p| netz_von[&(t.kennzeichen.as_str(), t.pin_nummer(p))];
            (t, s, s.pins.iter().map(netz).collect())
        })
        .collect()
}

/// Projektweit: alle Anschlüsse je Potenzial, über alle Blätter.
/// Ergebnis: Potenzial → Liste (Blattnummer, Anschluss), sortiert.
/// Grundlage für die Seitenverweise ("L1 geht weiter auf Blatt 2").
pub fn potenzial_anschluesse(projekt: &Projekt) -> BTreeMap<String, Vec<(usize, Anschluss)>> {
    potenzial_anschluesse_mit(&alle_netzlisten(projekt))
}

/// Wie `potenzial_anschluesse`, mit schon berechneten Netzlisten aller Blätter.
pub fn potenzial_anschluesse_mit(netze: &[Netzliste]) -> BTreeMap<String, Vec<(usize, Anschluss)>> {
    let mut ergebnis: BTreeMap<String, Vec<(usize, Anschluss)>> = BTreeMap::new();
    for (i, liste) in netze.iter().enumerate() {
        for netz in &liste.netze {
            for p in netz.potenziale.iter().chain(&netz.unterbrechungen) {
                if !ergebnis.contains_key(p) {
                    ergebnis.insert(p.clone(), Vec::new());
                }
                let eintraege = ergebnis.get_mut(p).expect("gerade angelegt");
                eintraege.extend(netz.anschluesse.iter().map(|a| (i + 1, a.clone())));
            }
        }
    }
    for eintraege in ergebnis.values_mut() {
        eintraege.sort();
    }
    ergebnis
}

/// Auf welchen Blättern (Nummer ab 1) kommt ein Potenzial oder ein
/// Unterbrechungspunkt vor? Nur wo auch etwas angeschlossen ist.
pub fn potenzial_blaetter(netze: &[Netzliste]) -> BTreeMap<String, Vec<usize>> {
    let mut ergebnis: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, liste) in netze.iter().enumerate() {
        for netz in &liste.netze {
            for p in netz.potenziale.iter().chain(&netz.unterbrechungen) {
                if !ergebnis.contains_key(p) {
                    ergebnis.insert(p.clone(), Vec::new());
                }
                let nummern = ergebnis.get_mut(p).expect("gerade angelegt");
                if !netz.anschluesse.is_empty() && nummern.last() != Some(&(i + 1)) {
                    nummern.push(i + 1);
                }
            }
        }
    }
    ergebnis
}

/// Netzliste für ein Blatt berechnen. `None`, wenn es das Blatt nicht gibt.
pub fn netzliste(projekt: &Projekt, blatt: Id) -> Option<Netzliste> {
    Some(berechnen(projekt, projekt.blatt(blatt)?))
}

/// Ist der Plan so groß, dass mehrere Prozessorkerne helfen? (über 2000 Bauteile)
pub fn viele_teile(projekt: &Projekt) -> bool {
    projekt
        .blaetter
        .iter()
        .map(|b| b.bauteile.len())
        .sum::<usize>()
        > 2000
}

/// Netzlisten aller Blätter, in der Reihenfolge der Blätter.
/// Wer mehrere Auswertungen braucht, rechnet sie nur einmal (siehe `NetzSpeicher`).
pub fn alle_netzlisten(projekt: &Projekt) -> Vec<Netzliste> {
    parallel(&projekt.blaetter, viele_teile(projekt), |b| {
        berechnen(projekt, b)
    })
}

mod berechnen;
use berechnen::berechnen;
mod speicher;
pub use speicher::NetzSpeicher;

#[cfg(test)]
mod tests;
