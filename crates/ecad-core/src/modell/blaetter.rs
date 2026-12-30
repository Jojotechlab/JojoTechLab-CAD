//! Blätter verwalten: anlegen, umbenennen, kopieren, sortieren, löschen.
//!
//! ```text
//!   1 Übersicht         1 Übersicht
//!   2 Motor       ──▶   2 Motor
//!   3 Steuerung         3 Motor (Kopie)    -M1 heißt hier -M2
//!                       4 Steuerung        war vorher Blatt 3
//! ```
//!
//! Die Blattnummer ist die Stelle in der Liste. Querverweise wie "3.B4" werden
//! daraus berechnet und stimmen nach dem Sortieren von selbst. Von Hand
//! geschriebene Verweise und Leitungsnummern ("7.3") ändert das Programm nicht.

use super::*;
use crate::teilplan::{Teilplan, neues_kennzeichen, umbenennen};

impl Blatt {
    /// Leeres Blatt.
    pub fn leer(id: Id, name: impl Into<String>) -> Blatt {
        Blatt {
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
        }
    }
}

impl Projekt {
    /// Neues, leeres Blatt am Ende anlegen.
    pub fn blatt_anlegen(&mut self, name: impl Into<String>) -> Id {
        let id = self.neue_id();
        self.blaetter.push(Blatt::leer(id, name));
        id
    }

    /// Stelle in der Liste (ab 0).
    fn blatt_stelle(&self, id: Id) -> Option<usize> {
        self.blaetter.iter().position(|b| b.id == id)
    }

    /// Blattnummer (ab 1) = Reihenfolge im Projekt.
    pub fn blatt_nummer(&self, id: Id) -> Option<usize> {
        self.blatt_stelle(id).map(|i| i + 1)
    }

    /// Nachbarblatt: `schritt` = +1 nächstes, -1 vorheriges. `None` am Anfang/Ende.
    pub fn nachbar_blatt(&self, id: Id, schritt: isize) -> Option<Id> {
        let ziel = self.blatt_stelle(id)?.checked_add_signed(schritt)?;
        self.blaetter.get(ziel).map(|b| b.id)
    }

    /// Blatt umbenennen.
    pub fn blatt_umbenennen(&mut self, id: Id, name: impl Into<String>) -> Result<(), Fehler> {
        self.blatt_mut(id)?.name = name.into();
        Ok(())
    }

    /// Blatt an eine andere Stelle schieben. `nummer` = neue Blattnummer ab 1
    /// (zu groß = ans Ende). Die anderen Blätter rücken auf.
    pub fn blatt_verschieben(&mut self, id: Id, nummer: usize) -> Result<(), Fehler> {
        let alt = self.blatt_stelle(id).ok_or(Fehler::BlattUnbekannt(id))?;
        let neu = nummer.clamp(1, self.blaetter.len()) - 1;
        if neu < alt {
            self.blaetter[neu..=alt].rotate_right(1);
        } else {
            self.blaetter[alt..=neu].rotate_left(1);
        }
        Ok(())
    }

    /// Blatt mit allem löschen, was darauf steht. Gibt das Blatt zurück.
    /// Das letzte Blatt bleibt: Ein Plan braucht mindestens eins.
    pub fn blatt_loeschen(&mut self, id: Id) -> Result<Blatt, Fehler> {
        let stelle = self.blatt_stelle(id).ok_or(Fehler::BlattUnbekannt(id))?;
        if self.blaetter.len() == 1 {
            return Err(Fehler::LetztesBlatt);
        }
        // Das einzige Blatt der Platine bleibt in der Auswahl stehen: Eine leere
        // Liste hieße "alle Blätter", dann kämen fremde Teile auf die Platine.
        if let Some(p) = &mut self.platine
            && p.blaetter.len() > 1
        {
            p.blaetter.retain(|b| *b != id);
        }
        Ok(self.blaetter.remove(stelle))
    }

    /// Blatt mit allem kopieren. Die Kopie steht direkt dahinter. Ihre Geräte
    /// bekommen freie Kennzeichen, denn jedes Gerät gibt es nur einmal. Was
    /// zusammengehört (Spule und Kontakt von -K1), gehört auch in der Kopie zusammen.
    pub fn blatt_kopieren(&mut self, id: Id) -> Result<Id, Fehler> {
        let stelle = self.blatt_stelle(id).ok_or(Fehler::BlattUnbekannt(id))?;
        let mut neu = self.blaetter[stelle].clone();
        neu.id = self.neue_id();
        neu.name = self.name_der_kopie(&neu.name);
        let benutzt = |t: &Bauteil| {
            let s = self.symbole.get(&t.symbol)?;
            Some((s.name.clone(), s.clone()))
        };
        let namen = self.neue_namen(&Teilplan {
            symbole: neu.bauteile.iter().filter_map(benutzt).collect(),
            bauteile: neu.bauteile.clone(),
            ..Teilplan::default()
        });
        // Verweise von Hand zeigen auf das alte Gerät, "ausblenden" gilt weiter
        let nur_ausblenden = |v: &mut Option<String>| {
            v.take_if(|t| t.trim() != crate::verweise::AUSBLENDEN);
        };
        for t in &mut neu.bauteile {
            t.id = self.neue_id();
            t.kennzeichen = neues_kennzeichen(&t.kennzeichen, &namen);
            nur_ausblenden(&mut t.verweis);
        }
        for l in &mut neu.leitungen {
            l.id = self.neue_id();
            // Die Nummer gehört zum alten Netz, Farbe und Querschnitt bleiben
            l.nummer.clear();
        }
        for s in &mut neu.schienen {
            s.id = self.neue_id();
            nur_ausblenden(&mut s.verweis_links);
            nur_ausblenden(&mut s.verweis_rechts);
        }
        for r in &mut neu.raeume {
            r.id = self.neue_id();
        }
        for t in &mut neu.texte {
            t.id = self.neue_id();
            t.text = umbenennen(&t.text, &namen);
        }
        let id = neu.id;
        self.blaetter.insert(stelle + 1, neu);
        Ok(id)
    }

    /// "Motor" → "Motor (Kopie)", beim nächsten Mal "Motor (Kopie 2)".
    fn name_der_kopie(&self, name: &str) -> String {
        // Kopie einer Kopie: nicht "Motor (Kopie) (Kopie)"
        let stamm = name
            .rsplit_once(" (Kopie")
            .filter(|(_, rest)| {
                let nummer = rest.strip_suffix(')').map(str::trim);
                nummer.is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
            })
            .map_or(name, |(stamm, _)| stamm);
        let gibt_es = |n: &String| self.blaetter.iter().any(|b| b.name == *n);
        std::iter::once(format!("{stamm} (Kopie)"))
            .chain((2..).map(|n| format!("{stamm} (Kopie {n})")))
            .find(|n| !gibt_es(n))
            .expect("es gibt immer einen freien Namen")
    }
}

#[cfg(test)]
#[path = "tests_blaetter.rs"]
mod tests;
