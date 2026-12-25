//! Welches Formblatt gilt für welches Blatt?
//!
//! Eigenes Formblatt des Blatts → Formblatt des Projekts → automatischer Rahmen.
//! Hat ein Blatt ein eigenes Papierformat, passt das Projekt-Formblatt nicht:
//! dann gilt ohne eigenes Formblatt der automatische Rahmen.

use std::borrow::Cow;

use super::*;
use crate::formblatt::{Beschriftung, erzeugen};

impl Projekt {
    /// Gezeichnetes Formblatt für ein Blatt. `None` = automatischer Rahmen.
    pub fn formblatt_von(&self, blatt: Id) -> Option<&Formblatt> {
        let b = self.blatt(blatt)?;
        match (&b.formblatt, b.vorlage) {
            (Some(f), _) => Some(f),
            (None, None) => self.formblatt.as_ref(),
            (None, Some(_)) => None,
        }
    }

    /// Formblatt zum Zeichnen: gezeichnet oder automatisch erzeugt.
    pub fn formblatt_oder_rahmen(&self, blatt: Id) -> Cow<'_, Formblatt> {
        match self.formblatt_von(blatt) {
            Some(f) => Cow::Borrowed(f),
            None => Cow::Owned(erzeugen(&self.format_von(blatt), Beschriftung::default())),
        }
    }

    /// Hat das Blatt eine eigene Vorlage (Papier oder Formblatt)?
    pub fn hat_eigene_vorlage(&self, blatt: Id) -> bool {
        self.blatt(blatt)
            .is_some_and(|b| b.vorlage.is_some() || b.formblatt.is_some())
    }

    /// Formblatt zum Ändern. Aus dem automatischen Rahmen wird dabei eine Zeichnung.
    /// Geändert wird das Formblatt des Projekts oder das eigene des Blatts.
    pub fn formblatt_mut(&mut self, blatt: Id) -> Result<&mut Formblatt, Fehler> {
        let start = self
            .formblatt_von(blatt)
            .is_none()
            .then(|| self.formblatt_oder_rahmen(blatt).into_owned());
        let platz = if self.hat_eigene_vorlage(blatt) {
            &mut self.blatt_mut(blatt)?.formblatt
        } else {
            self.blatt_mut(blatt)?;
            &mut self.formblatt
        };
        Ok(platz.get_or_insert_with(|| start.unwrap_or_default()))
    }

    /// Formblatt setzen. `None` = wieder der automatische Rahmen.
    /// `alle` = für alle Blätter, das Papierformat dieses Blatts gilt dann auch überall.
    pub fn formblatt_setzen(
        &mut self,
        blatt: Id,
        formblatt: Option<Formblatt>,
        alle: bool,
    ) -> Result<(), Fehler> {
        let format = self.format_von(blatt);
        if alle {
            for b in &mut self.blaetter {
                b.formblatt = None;
            }
            self.vorlage_setzen(blatt, format, true)?;
            self.formblatt = formblatt;
        } else {
            let b = self.blatt_mut(blatt)?;
            b.formblatt = formblatt;
            // Eigenständig, auch wenn das Format gleich ist
            b.vorlage = Some(format);
        }
        Ok(())
    }

    /// Vorlage (Papier + Formblatt) dieses Blatts für alle Blätter übernehmen
    /// oder nur für dieses Blatt lösen. Aussehen des Blatts bleibt gleich.
    pub fn vorlage_umschalten(&mut self, blatt: Id, alle: bool) -> Result<(), Fehler> {
        let formblatt = self.formblatt_von(blatt).cloned();
        self.formblatt_setzen(blatt, formblatt, alle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Papier;

    #[test]
    fn projekt_formblatt_und_eigenes() {
        let mut p = Projekt::neu("Test");
        let (a, b) = (p.blatt_anlegen("1"), p.blatt_anlegen("2"));
        assert!(p.formblatt_von(a).is_none());
        // Ändern macht aus dem automatischen Rahmen eine Zeichnung für alle
        p.formblatt_mut(a).unwrap().elemente.truncate(1);
        assert_eq!(p.formblatt_von(b).unwrap().elemente.len(), 1);
        // Nur Blatt 2 leer (ohne Rahmen)
        p.formblatt_setzen(b, Some(Formblatt::default()), false)
            .unwrap();
        assert!(p.formblatt_oder_rahmen(b).elemente.is_empty());
        assert_eq!(p.formblatt_von(a).unwrap().elemente.len(), 1);
        // Blatt 2 zurück auf automatisch: nicht das Formblatt vom Projekt
        p.formblatt_setzen(b, None, false).unwrap();
        assert!(p.formblatt_von(b).is_none() && p.hat_eigene_vorlage(b));
        // Andere Spalten für alle: Blatt 1 gehört zum Projekt, Blatt 2 folgt mit
        let neu = Blattformat::neu(Papier::A4, true, 5, 5).unwrap();
        p.vorlage_setzen(a, neu, true).unwrap();
        assert_eq!(p.format_von(b), neu);
        // Lösen und wieder verbinden: Aussehen bleibt
        p.vorlage_umschalten(b, false).unwrap();
        assert!(p.hat_eigene_vorlage(b));
        assert_eq!(p.formblatt_von(b), p.formblatt_von(a));
        // Gezeichnetes eigenes Blatt behält sein Papier
        p.vorlage_setzen(a, Blattformat::a4_quer(), true).unwrap();
        assert_eq!(p.format_von(b), neu);
        // Für alle: eigenes ist weg
        p.formblatt_setzen(a, None, true).unwrap();
        assert!(p.formblatt_von(b).is_none() && !p.hat_eigene_vorlage(b));
        assert_eq!(p.format_von(b), p.format_von(a));
        let text = serde_json::to_string(&p).unwrap();
        assert!(!text.contains("formblatt"), "nichts Neues in der Datei");
    }

    #[test]
    fn anderes_papier_nimmt_nicht_das_projekt_formblatt() {
        let mut p = Projekt::neu("Test");
        let (a, b) = (p.blatt_anlegen("1"), p.blatt_anlegen("2"));
        p.formblatt_mut(a).unwrap();
        let a3 = Blattformat::neu(Papier::A3, true, 12, 10).unwrap();
        p.vorlage_setzen(b, a3, false).unwrap();
        assert!(p.formblatt_von(b).is_none());
        p.formblatt_mut(b).unwrap().elemente.clear();
        assert!(!p.formblatt_von(a).unwrap().elemente.is_empty());
    }
}
