//! Netzlisten merken: nach einer Änderung nur die geänderten Blätter neu rechnen.
//!
//! ```text
//!  Blatt 1  gleich    ──▶ gemerkte Netzliste
//!  Blatt 2  geändert  ──▶ neu berechnen
//!  Blatt 3  gleich    ──▶ gemerkte Netzliste
//! ```
//!
//! Verglichen wird der Inhalt, nicht ein "geändert"-Schalter. So kann keine
//! veraltete Netzliste stehen bleiben (wichtig für die Kurzschluss-Prüfung).

use std::collections::BTreeMap;

use super::{Netzliste, berechnen, viele_teile};
use crate::modell::{Blatt, Projekt, SymbolDef};
use crate::potenziale::Potenzial;
use crate::schnell::parallel;

/// Gemerkte Netzlisten eines Projekts.
#[derive(Debug, Clone, Default)]
pub struct NetzSpeicher {
    symbole: BTreeMap<String, SymbolDef>,
    potenziale: Vec<Potenzial>,
    /// Stand der Blätter, zu dem `listen` gehört
    blaetter: Vec<Blatt>,
    listen: Vec<Netzliste>,
    stand: u64,
}

impl NetzSpeicher {
    /// Auf den Stand von `projekt` bringen. Gibt zurück, wie viele Blätter
    /// neu berechnet wurden.
    pub fn aktualisieren(&mut self, projekt: &Projekt) -> usize {
        // Symbole und Potenziale wirken auf alle Blätter
        if self.symbole != projekt.symbole || self.potenziale != projekt.potenziale {
            self.symbole = projekt.symbole.clone();
            self.potenziale = projekt.potenziale.clone();
            self.blaetter.clear();
            self.stand += 1;
        }
        if self.blaetter.len() > projekt.blaetter.len() {
            self.blaetter.truncate(projekt.blaetter.len());
            self.stand += 1;
        }
        self.listen.truncate(self.blaetter.len());
        // Vergleichen und rechnen: große Pläne auf mehreren Kernen
        let nummern: Vec<usize> = (0..projekt.blaetter.len()).collect();
        let neu = parallel(&nummern, viele_teile(projekt), |&i| {
            let blatt = &projekt.blaetter[i];
            (self.blaetter.get(i) != Some(blatt))
                .then(|| (blatt.clone(), berechnen(projekt, blatt)))
        });
        let mut anzahl = 0;
        for (i, (blatt, liste)) in neu
            .into_iter()
            .enumerate()
            .filter_map(|(i, n)| Some((i, n?)))
        {
            if i < self.blaetter.len() {
                self.blaetter[i] = blatt;
                self.listen[i] = liste;
            } else {
                self.blaetter.push(blatt);
                self.listen.push(liste);
            }
            anzahl += 1;
        }
        self.stand += u64::from(anzahl > 0);
        anzahl
    }

    /// Zähler: ändert sich, sobald sich am Plan etwas geändert hat. Gleicher
    /// Stand = Auswertungen für das ganze Projekt dürfen stehen bleiben.
    pub fn stand(&self) -> u64 {
        self.stand
    }

    /// Netzlisten in der Reihenfolge der Blätter (Stand der letzten Aktualisierung).
    pub fn listen(&self) -> &[Netzliste] {
        &self.listen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::tests::schalter_lampe;
    use crate::netze::alle_netzlisten;
    use crate::{Laenge, Punkt};

    /// Aktualisieren und mit der vollen Rechnung vergleichen.
    fn pruefe(s: &mut NetzSpeicher, p: &Projekt, neu: usize) {
        assert_eq!(s.aktualisieren(p), neu);
        assert_eq!(s.listen(), alle_netzlisten(p));
    }

    #[test]
    fn rechnet_nur_geaenderte_blaetter() {
        let (mut p, b1) = schalter_lampe();
        let b2 = p.blatt_anlegen("2");
        p.blatt_anlegen("3");
        let mut s = NetzSpeicher::default();
        pruefe(&mut s, &p, 3);
        pruefe(&mut s, &p, 0);
        // Leitung auf Blatt 2, dann Bauteil auf Blatt 1 weg
        p.leitung_ziehen(b2, &[Punkt::mm(10, 10), Punkt::mm(50, 10)])
            .unwrap();
        pruefe(&mut s, &p, 1);
        let teil = p.blatt(b1).unwrap().bauteile[0].id;
        p.bauteil_loeschen(teil).unwrap();
        pruefe(&mut s, &p, 1);
        // Blatt entfernen und einfügen
        p.blaetter.remove(0);
        pruefe(&mut s, &p, 2);
        p.blatt_anlegen("4");
        pruefe(&mut s, &p, 1);
    }

    #[test]
    fn symbol_und_potenzial_wirken_auf_alle_blaetter() {
        let (mut p, b1) = schalter_lampe();
        p.schiene_setzen(b1, "L1", Laenge::mm(5)).unwrap();
        p.blatt_anlegen("2");
        let mut s = NetzSpeicher::default();
        pruefe(&mut s, &p, 2);
        // Pin im Symbol verschoben: Verbindung ist weg
        let symbol = p.symbole.values_mut().next().unwrap();
        symbol.pins[0].position = Punkt::mm(77, 77);
        pruefe(&mut s, &p, 2);
        p.potenziale.remove(0);
        pruefe(&mut s, &p, 2);
    }
}
