//! Freie Texte setzen, ändern, löschen.

use super::*;

impl Projekt {
    /// Text auf ein Blatt setzen. Leerer Text ist nicht erlaubt.
    pub fn text_setzen(
        &mut self,
        blatt: Id,
        position: Punkt,
        text: impl Into<String>,
        hoehe: Laenge,
    ) -> Result<Id, Fehler> {
        let text = text.into();
        if text.trim().is_empty() {
            return Err(Fehler::TextLeer);
        }
        self.blatt_mut(blatt)?;
        let id = self.neue_id();
        self.blatt_mut(blatt)?.texte.push(Textfeld {
            id,
            position,
            text,
            hoehe,
        });
        Ok(id)
    }

    /// Text (auf irgendeinem Blatt) suchen.
    pub fn text(&self, id: Id) -> Option<&Textfeld> {
        let mut alle = self.blaetter.iter().flat_map(|b| &b.texte);
        alle.find(|t| t.id == id)
    }

    /// Text zum Ändern holen.
    pub fn text_mut(&mut self, id: Id) -> Result<&mut Textfeld, Fehler> {
        self.blaetter
            .iter_mut()
            .flat_map(|b| b.texte.iter_mut())
            .find(|t| t.id == id)
            .ok_or(Fehler::TextUnbekannt(id))
    }

    /// Text löschen.
    pub fn text_loeschen(&mut self, id: Id) -> Result<(), Fehler> {
        for b in &mut self.blaetter {
            if let Some(i) = b.texte.iter().position(|t| t.id == id) {
                b.texte.remove(i);
                return Ok(());
            }
        }
        Err(Fehler::TextUnbekannt(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_setzen_aendern_loeschen() {
        let mut p = Projekt::neu("T");
        let b = p.blatt_anlegen("1");
        let h = crate::texte::TEXT_HOEHE;
        assert_eq!(
            p.text_setzen(b, Punkt::mm(1, 1), "  ", h),
            Err(Fehler::TextLeer)
        );
        let id = p.text_setzen(b, Punkt::mm(10, 20), "A\nB", h).unwrap();
        assert!(p.pruefen().is_empty());
        let t = p.text(id).unwrap();
        assert_eq!(t.zeilen(&t.text)[1].0, Punkt::mm_f(10.0, 25.25));
        p.text_mut(id).unwrap().text = "Neu".into();
        assert_eq!(p.text(id).unwrap().text, "Neu");
        p.text_loeschen(id).unwrap();
        assert_eq!(p.text_loeschen(id), Err(Fehler::TextUnbekannt(id)));
    }
}
