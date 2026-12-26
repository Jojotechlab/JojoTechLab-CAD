//! Kennzeichen ändern. Alles, was über das Kennzeichen auf ein Gerät zeigt,
//! geht mit: Schrank-Aufbau, Platine und Kabel.

use std::collections::BTreeMap;

use super::*;

impl Projekt {
    /// Kennzeichen ändern, z. B. Kontakt "-K2" → "-K1" (gehört dann zum Schütz -K1).
    pub fn kennzeichen_aendern(&mut self, id: Id, neu: &str) -> Result<(), Fehler> {
        let neu = neu.trim();
        if neu.is_empty() {
            return Err(Fehler::KennzeichenLeer);
        }
        let teil = self
            .bauteil_nach_id(id)
            .ok_or(Fehler::BauteilUnbekannt(id))?;
        if self.ist_unterbrechung(teil) {
            self.bauteil_mut(id)?.kennzeichen = neu.to_string();
            return Ok(());
        }
        let alt = teil.kennzeichen.clone();
        let pins = self.pins_von(teil);
        let einpolig = self.ist_einpolig(teil);
        // Prüfen gegen alle ANDEREN Teile mit dem neuen Kennzeichen (gleiche Ansicht)
        let belegt = self
            .blaetter
            .iter()
            .flat_map(|b| &b.bauteile)
            .filter(|t| t.id != id && t.kennzeichen == neu && self.ist_einpolig(t) == einpolig)
            .any(|t| self.pins_von(t).iter().any(|p| pins.contains(p)));
        if belegt {
            return Err(Fehler::KennzeichenDoppelt(neu.to_string()));
        }
        self.bauteil_mut(id)?.kennzeichen = neu.to_string();
        self.einzeln_mitnehmen(&alt, neu);
        self.stromkreis_angleichen(id);
        Ok(())
    }

    /// Nach dem Umbenennen eines Teils: Erst wenn kein Teil mehr so heißt,
    /// zieht das Gerät im Schrank, auf der Platine und an Kabeln um.
    fn einzeln_mitnehmen(&mut self, alt: &str, neu: &str) {
        let teile = || self.blaetter.iter().flat_map(|b| &b.bauteile);
        let alt_da = teile().any(|t| t.kennzeichen == alt);
        let geraet_da = teile().any(|t| geraet_von(&t.kennzeichen) == geraet_von(alt));
        // Neuer Name ist schon eingebaut: Teil kommt zu einem vorhandenen Gerät
        let neu_eingebaut = self.platten.iter().any(|p| p.einbau(neu).is_some())
            || self.platine.as_ref().is_some_and(|p| p.teil(neu).is_some());
        if !alt_da && !neu_eingebaut {
            self.einbau_umbenennen(&BTreeMap::from([(alt.to_string(), neu.to_string())]));
        }
        if !geraet_da {
            self.kabel_umbenennen(&BTreeMap::from([(
                geraet_von(alt).to_string(),
                geraet_von(neu).to_string(),
            )]));
        }
    }

    /// Geräte im Schrank-Aufbau und auf der Platine umbenennen (alt → neu).
    /// Alle auf einmal, damit sich -K1 und -K2 tauschen können.
    pub fn einbau_umbenennen(&mut self, namen: &BTreeMap<String, String>) {
        let ersetzen = |k: &mut String| {
            if let Some(neu) = namen.get(k.as_str()) {
                *k = neu.clone();
            }
        };
        for e in self.platten.iter_mut().flat_map(|p| &mut p.geraete) {
            ersetzen(&mut e.kennzeichen);
        }
        for t in self.platine.iter_mut().flat_map(|p| &mut p.teile) {
            ersetzen(&mut t.kennzeichen);
            // Automatische Netznamen enthalten das Kennzeichen: "Netz(-R1:1)"
            for netz in t.netze.values_mut() {
                let neu = netz
                    .strip_prefix("Netz(")
                    .and_then(|n| n.strip_suffix(')'))
                    .and_then(|n| n.rsplit_once(':'))
                    .and_then(|(k, pin)| Some(format!("Netz({}:{pin})", namen.get(k)?)));
                if let Some(neu) = neu {
                    *netz = neu;
                }
            }
        }
    }

    /// Kabel-Enden ("-X5", "-M2") umbenennen (alt → neu).
    pub fn kabel_umbenennen(&mut self, namen: &BTreeMap<String, String>) {
        for kabel in &mut self.kabel {
            for ende in [&mut kabel.von, &mut kabel.nach] {
                if let Some(neu) = namen.get(ende.as_str()) {
                    *ende = neu.clone();
                }
            }
        }
    }
}
