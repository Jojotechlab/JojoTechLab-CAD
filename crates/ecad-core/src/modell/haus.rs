//! Räume und Stromkreise (Haus) (ausgelagert aus modell.rs, unverändert).

use super::*;

impl Projekt {
    /// Raum anlegen (zwei beliebige Ecken). Gibt die Id zurück.
    pub fn raum_anlegen(
        &mut self,
        blatt: Id,
        name: impl Into<String>,
        a: Punkt,
        b: Punkt,
    ) -> Result<Id, Fehler> {
        self.blatt_mut(blatt)?;
        let id = self.neue_id();
        let raum = Raum::neu(id, name, a, b);
        self.blatt_mut(blatt)?.raeume.push(raum);
        Ok(id)
    }

    /// Raum löschen (in allen Blättern gesucht).
    pub fn raum_loeschen(&mut self, id: Id) -> Result<(), Fehler> {
        for b in &mut self.blaetter {
            if let Some(i) = b.raeume.iter().position(|r| r.id == id) {
                b.raeume.remove(i);
                return Ok(());
            }
        }
        Err(Fehler::RaumUnbekannt(id))
    }

    /// Raum zum Ändern (z. B. Name).
    pub fn raum_mut(&mut self, id: Id) -> Result<&mut Raum, Fehler> {
        self.blaetter
            .iter_mut()
            .flat_map(|b| b.raeume.iter_mut())
            .find(|r| r.id == id)
            .ok_or(Fehler::RaumUnbekannt(id))
    }

    /// In welchem Raum liegt ein Punkt? (Kleinster Raum gewinnt, falls verschachtelt.)
    pub fn raum_bei(&self, blatt: Id, p: Punkt) -> Option<&Raum> {
        self.blatt(blatt)?
            .raeume
            .iter()
            .filter(|r| r.enthaelt(p))
            .min_by_key(|r| (r.max.x - r.min.x).0 as i128 * (r.max.y - r.min.y).0 as i128)
    }

    /// Nächster freier Raumname auf dem Blatt: "Raum 1", "Raum 2", …
    pub fn naechster_raumname(&self, blatt: Id) -> String {
        let namen: Vec<&str> = self
            .blatt(blatt)
            .map(|b| b.raeume.iter().map(|r| r.name.as_str()).collect())
            .unwrap_or_default();
        (1..)
            .map(|n| format!("Raum {n}"))
            .find(|n| !namen.contains(&n.as_str()))
            .expect("es gibt immer einen freien Namen")
    }

    /// Stromkreis suchen.
    pub fn stromkreis(&self, name: &str) -> Option<&Stromkreis> {
        self.stromkreise.iter().find(|s| s.name == name)
    }

    /// Neuen Stromkreis anlegen. Name muss eindeutig und nicht leer sein.
    pub fn stromkreis_anlegen(&mut self, kreis: Stromkreis) -> Result<(), Fehler> {
        if kreis.name.trim().is_empty() {
            return Err(Fehler::StromkreisLeer);
        }
        if self.stromkreis(&kreis.name).is_some() {
            return Err(Fehler::StromkreisDoppelt(kreis.name));
        }
        self.stromkreise.push(kreis);
        Ok(())
    }

    /// Stromkreis ändern. Bei neuem Namen werden die Bauteile mit umbenannt.
    pub fn stromkreis_aendern(&mut self, name: &str, neu: Stromkreis) -> Result<(), Fehler> {
        if neu.name.trim().is_empty() {
            return Err(Fehler::StromkreisLeer);
        }
        let index = self
            .stromkreise
            .iter()
            .position(|s| s.name == name)
            .ok_or_else(|| Fehler::StromkreisUnbekannt(name.to_string()))?;
        if neu.name != name && self.stromkreis(&neu.name).is_some() {
            return Err(Fehler::StromkreisDoppelt(neu.name));
        }
        for teil in self.blaetter.iter_mut().flat_map(|b| &mut b.bauteile) {
            if teil.stromkreis.as_deref() == Some(name) {
                teil.stromkreis = Some(neu.name.clone());
            }
        }
        self.stromkreise[index] = neu;
        Ok(())
    }

    /// Stromkreis löschen. Bauteile verlieren die Zuordnung.
    pub fn stromkreis_loeschen(&mut self, name: &str) -> Result<(), Fehler> {
        let vorher = self.stromkreise.len();
        self.stromkreise.retain(|s| s.name != name);
        if self.stromkreise.len() == vorher {
            return Err(Fehler::StromkreisUnbekannt(name.to_string()));
        }
        for teil in self.blaetter.iter_mut().flat_map(|b| &mut b.bauteile) {
            if teil.stromkreis.as_deref() == Some(name) {
                teil.stromkreis = None;
            }
        }
        Ok(())
    }

    /// Bauteil einem Stromkreis zuordnen (`None` = keinem). Das gleiche Gerät in
    /// der anderen Ansicht geht mit, außer es hat dort bewusst einen anderen.
    pub fn stromkreis_zuordnen(&mut self, id: Id, kreis: Option<&str>) -> Result<(), Fehler> {
        if let Some(k) = kreis
            && self.stromkreis(k).is_none()
        {
            return Err(Fehler::StromkreisUnbekannt(k.to_string()));
        }
        let neu = kreis.map(str::to_string);
        let alt = std::mem::replace(&mut self.bauteil_mut(id)?.stromkreis, neu.clone());
        for id in self.gleicher_stromkreis(id) {
            let t = self.bauteil_mut(id)?;
            if t.stromkreis.is_none() || t.stromkreis == alt {
                t.stromkreis = neu.clone();
            }
        }
        Ok(())
    }

    /// Nächster freier Stromkreis-Name: F1, F2, …
    pub fn naechster_stromkreis(&self) -> String {
        (1..)
            .map(|n| format!("F{n}"))
            .find(|k| self.stromkreis(k).is_none())
            .expect("es gibt immer einen freien Namen")
    }
}
