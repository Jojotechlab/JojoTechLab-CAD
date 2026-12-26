//! Prüfregeln für das Projekt (ausgelagert aus modell.rs, unverändert).

use super::*;

use crate::schnell::SchnellSet;

impl Projekt {
    /// Ganzes Projekt auf Widersprüche prüfen (z. B. nach dem Laden).
    /// Gibt alle gefundenen Fehler zurück, leer = alles in Ordnung.
    pub fn pruefen(&self) -> Vec<Fehler> {
        let mut fehler = Vec::new();
        for (schluessel, symbol) in &self.symbole {
            if *schluessel != symbol.name {
                fehler.push(Fehler::SymbolnameFalsch(schluessel.clone()));
            }
        }
        let mut ids = SchnellSet::default();
        let mut kennzeichen = SchnellSet::default();
        let mut id_pruefen = |id: Id, fehler: &mut Vec<Fehler>| {
            if !ids.insert(id) {
                fehler.push(Fehler::IdDoppelt(id));
            }
            if id.0 >= self.naechste_id {
                fehler.push(Fehler::IdZuGross(id));
            }
        };
        let mut kreise = SchnellSet::default();
        for k in &self.stromkreise {
            if k.name.trim().is_empty() {
                fehler.push(Fehler::StromkreisLeer);
            } else if !kreise.insert(k.name.as_str()) {
                fehler.push(Fehler::StromkreisDoppelt(k.name.clone()));
            }
        }
        let mut namen = SchnellSet::default();
        for p in &self.potenziale {
            if !namen.insert(p.name.as_str()) {
                fehler.push(Fehler::PotenzialDoppelt(p.name.clone()));
            }
        }
        for blatt in &self.blaetter {
            id_pruefen(blatt.id, &mut fehler);
            for schiene in &blatt.schienen {
                id_pruefen(schiene.id, &mut fehler);
                if !namen.contains(schiene.potenzial.as_str()) {
                    fehler.push(Fehler::PotenzialUnbekannt(schiene.potenzial.clone()));
                }
            }
            for teil in &blatt.bauteile {
                id_pruefen(teil.id, &mut fehler);
                if let Some(k) = &teil.stromkreis
                    && self.stromkreis(k).is_none()
                {
                    fehler.push(Fehler::StromkreisUnbekannt(k.clone()));
                }
                if !self.symbole.contains_key(&teil.symbol) {
                    fehler.push(Fehler::SymbolUnbekannt(teil.symbol.clone()));
                }
                // Unterbrechungspunkte: gleicher Name mehrfach erlaubt
                let pins = if self.ist_unterbrechung(teil) {
                    Vec::new()
                } else {
                    self.pins_von(teil)
                };
                // Grundriss und Stromlaufplan haben eigene Anschlüsse
                let einpolig = self.ist_einpolig(teil);
                for pin in pins {
                    if !kennzeichen.insert((teil.kennzeichen.as_str(), einpolig, pin)) {
                        fehler.push(Fehler::KennzeichenDoppelt(teil.kennzeichen.clone()));
                    }
                }
            }
            for raum in &blatt.raeume {
                id_pruefen(raum.id, &mut fehler);
            }
            for text in &blatt.texte {
                id_pruefen(text.id, &mut fehler);
            }
            for leitung in &blatt.leitungen {
                id_pruefen(leitung.id, &mut fehler);
                if leitung.punkte.len() < 2 {
                    fehler.push(Fehler::LeitungZuKurz);
                }
            }
        }
        fehler
    }

    /// Anschlüsse, die mehrfach vorkommen: (Kennzeichen, einpolig, Pin).
    pub(super) fn doppelte_anschluesse(
        &self,
    ) -> std::collections::BTreeSet<(String, bool, String)> {
        let mut gesehen = std::collections::BTreeSet::new();
        let mut doppelt = std::collections::BTreeSet::new();
        for teil in self.blaetter.iter().flat_map(|b| &b.bauteile) {
            if self.ist_unterbrechung(teil) {
                continue; // gleicher Name mehrfach erlaubt
            }
            let einpolig = self.ist_einpolig(teil);
            for pin in self.pins_von(teil) {
                if !gesehen.insert((teil.kennzeichen.as_str(), einpolig, pin)) {
                    doppelt.insert((teil.kennzeichen.clone(), einpolig, pin.to_string()));
                }
            }
        }
        doppelt
    }

    /// Absolute Position eines Pins auf dem Blatt.
    pub fn pin_position(&self, bauteil: &Bauteil, pin: &str) -> Option<Punkt> {
        let symbol = self.symbole.get(&bauteil.symbol)?;
        let pin = symbol.pins.iter().find(|p| bauteil.pin_nummer(p) == pin)?;
        Some(bauteil.lage.anwenden(pin.position))
    }
}
