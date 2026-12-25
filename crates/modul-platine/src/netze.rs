//! Netze über mehrere Blätter für die Platine.
//!
//! Die Netzliste rechnet pro Blatt. Hier werden die Netze zusammengeführt:
//! - gleiches Potenzial (z. B. "24V+") = gleiches Netz
//! - gleicher Anschluss auf zwei Blättern (z. B. Unterbrechungspunkt) = gleiches Netz
//!
//! Netznamen: Potenzial, sonst "Netz(-R1:1)" nach dem ersten Anschluss.
//! So gibt es keine Verwechslung mit dem Neutralleiter "N".

use std::collections::BTreeMap;

use ecad_core::{Anschluss, Id, Projekt, netzliste};

use crate::netze_gruppen::Gruppen;

/// Ein Netz auf der Platine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatinenNetz {
    pub name: String,
    /// Sortiert
    pub anschluesse: Vec<Anschluss>,
}

/// Netze der gewählten Blätter (leer = alle Blätter), sortiert nach Name.
pub fn netze_fuer(projekt: &Projekt, blaetter: &[Id]) -> Vec<PlatinenNetz> {
    // Alle Netze aller Blätter einsammeln
    let mut roh: Vec<(Vec<Anschluss>, Vec<String>)> = Vec::new();
    for blatt in &projekt.blaetter {
        if !blaetter.is_empty() && !blaetter.contains(&blatt.id) {
            continue;
        }
        if let Some(liste) = netzliste(projekt, blatt.id) {
            for n in liste.netze {
                roh.push((n.anschluesse.clone(), n.namen()));
            }
        }
    }
    // Zusammenführen über gemeinsame Anschlüsse und Potenziale
    let mut gruppen = Gruppen::neu(roh.len());
    let mut erster: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (anschluesse, potenziale)) in roh.iter().enumerate() {
        let schluessel = anschluesse
            .iter()
            .map(|a| format!("A {a}"))
            .chain(potenziale.iter().map(|p| format!("P {p}")));
        for s in schluessel {
            match erster.get(&s) {
                Some(&j) => {
                    gruppen.verbinden(j, i);
                }
                None => {
                    erster.insert(s, i);
                }
            }
        }
    }
    let mut sammeln: BTreeMap<usize, (Vec<Anschluss>, Vec<String>)> = BTreeMap::new();
    for (i, (anschluesse, potenziale)) in roh.into_iter().enumerate() {
        let w = gruppen.wurzel(i);
        let eintrag = sammeln.entry(w).or_default();
        eintrag.0.extend(anschluesse);
        eintrag.1.extend(potenziale);
    }
    let mut netze: Vec<PlatinenNetz> = sammeln
        .into_values()
        .filter_map(|(mut a, mut p)| {
            a.sort();
            a.dedup();
            p.sort();
            p.dedup();
            let name = match p.first() {
                Some(pot) => pot.clone(),
                None => format!("Netz({})", a.first()?),
            };
            Some(PlatinenNetz {
                name,
                anschluesse: a,
            })
        })
        .collect();
    netze.sort_by(|a, b| a.name.cmp(&b.name));
    netze
}
