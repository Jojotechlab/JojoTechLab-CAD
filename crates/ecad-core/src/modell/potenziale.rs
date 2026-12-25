//! Potenziale und Schienen (ausgelagert aus modell.rs, unverändert).

use super::*;

impl Projekt {
    /// Potenzial nach Name suchen.
    pub fn potenzial(&self, name: &str) -> Option<&Potenzial> {
        self.potenziale.iter().find(|p| p.name == name)
    }

    /// Neues Potenzial anlegen. Der Name muss eindeutig sein.
    pub fn potenzial_anlegen(&mut self, potenzial: Potenzial) -> Result<(), Fehler> {
        if self.potenzial(&potenzial.name).is_some() {
            return Err(Fehler::PotenzialDoppelt(potenzial.name));
        }
        self.potenziale.push(potenzial);
        Ok(())
    }

    /// Schiene über die ganze Breite des Zeichenbereichs auf Höhe `y` setzen.
    pub fn schiene_setzen(&mut self, blatt: Id, potenzial: &str, y: Laenge) -> Result<Id, Fehler> {
        if self.potenzial(potenzial).is_none() {
            return Err(Fehler::PotenzialUnbekannt(potenzial.to_string()));
        }
        self.blatt_mut(blatt)?;
        let bereich = self.format_von(blatt).zeichenbereich();
        let id = self.neue_id();
        self.blatt_mut(blatt)?.schienen.push(Schiene {
            id,
            potenzial: potenzial.to_string(),
            y,
            von: bereich.min.x,
            bis: bereich.max.x,
            verweis_links: None,
            verweis_rechts: None,
        });
        Ok(id)
    }

    /// Schiene löschen.
    pub fn schiene_loeschen(&mut self, blatt: Id, schiene: Id) -> Result<(), Fehler> {
        let b = self.blatt_mut(blatt)?;
        let vorher = b.schienen.len();
        b.schienen.retain(|s| s.id != schiene);
        if b.schienen.len() == vorher {
            return Err(Fehler::SchieneUnbekannt(schiene));
        }
        Ok(())
    }

    /// Ganzen Satz setzen: obere Schienen ab `oben` nach unten,
    /// untere Schienen so, dass die letzte auf `unten` liegt. Abstand 5 mm.
    /// Fehlende Potenziale werden aus `Potenzial::standard()` ergänzt.
    pub fn schienen_satz(
        &mut self,
        blatt: Id,
        satz: SchienenSatz,
        oben: Laenge,
        unten: Laenge,
    ) -> Result<Vec<Id>, Fehler> {
        self.blatt_mut(blatt)?;
        let (obere, untere) = satz.namen();
        for name in obere.iter().chain(untere) {
            if self.potenzial(name).is_none()
                && let Some(p) = Potenzial::standard().into_iter().find(|p| p.name == *name)
            {
                self.potenziale.push(p);
            }
        }
        let mut ids = Vec::new();
        for (i, name) in obere.iter().enumerate() {
            let y = Laenge(oben.0 + SCHIENEN_ABSTAND.0 * i as i64);
            ids.push(self.schiene_setzen(blatt, name, y)?);
        }
        let n = untere.len() as i64;
        for (i, name) in untere.iter().enumerate() {
            let y = Laenge(unten.0 - SCHIENEN_ABSTAND.0 * (n - 1 - i as i64));
            ids.push(self.schiene_setzen(blatt, name, y)?);
        }
        Ok(ids)
    }

    /// Satz an der üblichen Stelle: oben 10 mm unter der Kopfzeile,
    /// unten 10 mm über dem Schriftfeld.
    pub fn schienen_satz_standard(
        &mut self,
        blatt: Id,
        satz: SchienenSatz,
    ) -> Result<Vec<Id>, Fehler> {
        let format = self.format_von(blatt);
        let oben = Laenge(format.zeichenbereich().min.y.0 + Laenge::mm(10).0);
        let unten = Laenge(Schriftfeld::bereich(&format).min.y.0 - Laenge::mm(10).0);
        self.schienen_satz(blatt, satz, oben, unten)
    }
}
