//! Mehrere Pläne gleichzeitig offen, jeder in einem Reiter.
//!
//! ```text
//!  [ haus.json ] [ schrank.json * x ] [ + ]
//!        │              └─ gezeigter Plan: liegt direkt im Programm
//!        └─ geparkt: Plan, Rückgängig-Schritte und Ansicht in `Geparkt`
//! ```

use super::*;
use datei::{DateiZustand, Vorhaben, kurzname};

struct Geparkt {
    projekt: Projekt,
    blatt: Id,
    ansicht: Ansicht,
    verlauf: ProjektVerlauf,
    datei: DateiZustand,
}

/// Alle Reiter. `None` = der gezeigte Plan.
pub(crate) struct Reiter {
    plaene: Vec<Option<Geparkt>>,
    jetzt: usize,
}

impl Default for Reiter {
    fn default() -> Self {
        Reiter {
            plaene: vec![None],
            jetzt: 0,
        }
    }
}

fn name(d: &DateiZustand) -> String {
    let n = d.pfad.as_deref().map(kurzname);
    let stern = if d.ungespeichert { " *" } else { "" };
    format!("{}{stern}", n.unwrap_or_else(|| "unbenannt".into()))
}

impl ElektroCadApp {
    /// Wartet eine Frage auf Antwort? Dann den Plan nicht wechseln.
    fn frage_offen(&self) -> bool {
        self.datei.frage.is_some()
            || self.datei.live.konflikt.is_some()
            || self.mehr.sicherung.frage.is_some()
    }

    fn parken(&mut self) {
        // Geparkte Pläne werden nicht mehr automatisch gesichert: jetzt noch einmal
        self.sichern_vor_wechsel();
        let g = Geparkt {
            projekt: self.projekt.clone(),
            blatt: self.blatt,
            ansicht: self.ansicht,
            verlauf: std::mem::replace(&mut self.verlauf, ProjektVerlauf::neu()),
            datei: std::mem::take(&mut self.datei),
        };
        let i = self.mehr.reiter.jetzt;
        self.mehr.reiter.plaene[i] = Some(g);
    }

    fn holen(&mut self, i: usize) {
        let Some(g) = self.mehr.reiter.plaene[i].take() else {
            return;
        };
        self.mehr.reiter.jetzt = i;
        self.projekt_setzen(g.projekt, None);
        self.verlauf = g.verlauf;
        self.datei = g.datei;
        self.blatt_wechseln(g.blatt);
        self.ansicht = g.ansicht;
        self.eingepasst = true;
    }

    pub(crate) fn reiter_wechseln(&mut self, i: usize) {
        if i != self.mehr.reiter.jetzt && !self.frage_offen() {
            self.parken();
            self.holen(i);
        }
    }

    /// Leeres Projekt in einem neuen Reiter.
    pub(crate) fn reiter_neu(&mut self) {
        if self.frage_offen() {
            return;
        }
        self.parken();
        self.mehr.reiter.plaene.push(None);
        self.mehr.reiter.jetzt = self.mehr.reiter.plaene.len() - 1;
        self.projekt_setzen(datei::leeres_projekt(), None);
        self.datei.notname = self.neuer_notname();
    }

    /// Datei in einem neuen Reiter öffnen. Ist sie schon offen: dorthin wechseln.
    pub(crate) fn reiter_oeffnen(&mut self, pfad: &std::path::Path) {
        let offen = |g: &Option<Geparkt>| {
            let d = g.as_ref().map_or(&self.datei, |g| &g.datei);
            d.pfad.as_deref() == Some(pfad)
        };
        if let Some(i) = self.mehr.reiter.plaene.iter().position(offen) {
            self.reiter_wechseln(i);
            return;
        }
        if self.frage_offen() {
            return;
        }
        self.reiter_neu();
        self.oeffnen(pfad);
        if self.datei.pfad.is_none() {
            // Datei kaputt: Reiter wieder zu, die Meldung mitnehmen
            let m = self.datei.meldung.take();
            self.reiter_schliessen();
            self.datei.meldung = m;
        }
    }

    /// Gezeigten Plan schließen (Fragen nach Änderungen kommen vorher).
    pub(crate) fn reiter_schliessen(&mut self) {
        let r = &mut self.mehr.reiter;
        if r.plaene.len() < 2 {
            return;
        }
        r.plaene.remove(r.jetzt);
        let i = r.jetzt.min(r.plaene.len() - 1);
        self.holen(i);
    }

    /// Beim Beenden: nächster Plan mit ungespeicherten Änderungen, nach dem
    /// noch nicht gefragt wurde.
    pub(crate) fn reiter_ungespeichert(&self) -> Option<usize> {
        self.mehr.reiter.plaene.iter().position(|g| {
            g.as_ref()
                .is_some_and(|g| g.datei.ungespeichert && !g.datei.beenden)
        })
    }

    /// Beenden abgebrochen: beim nächsten Mal wieder nach allen Plänen fragen.
    pub(crate) fn beenden_abbrechen(&mut self) {
        self.datei.beenden = false;
        for g in self.mehr.reiter.plaene.iter_mut().flatten() {
            g.datei.beenden = false;
        }
    }

    /// Zeile mit den Reitern. Nur bei mehr als einem Plan, das spart Platz.
    pub(crate) fn reiter_zeile(&mut self, ui: &mut egui::Ui) {
        if self.mehr.reiter.plaene.len() < 2 {
            return;
        }
        let (mut ziel, mut zu, mut neu) = (None, None, false);
        ui.horizontal_wrapped(|ui| {
            for (i, g) in self.mehr.reiter.plaene.iter().enumerate() {
                let d = g.as_ref().map_or(&self.datei, |g| &g.datei);
                let aktiv = i == self.mehr.reiter.jetzt;
                let r = ui.selectable_label(aktiv, name(d));
                let r = match &d.pfad {
                    Some(p) => r.on_hover_text(p.display().to_string()),
                    None => r,
                };
                if r.clicked() {
                    ziel = Some(i);
                }
                if ui.small_button("x").on_hover_text("Schließen").clicked() {
                    zu = Some(i);
                }
                ui.separator();
            }
            neu = ui
                .small_button("+")
                .on_hover_text("Neuer Plan in einem neuen Reiter")
                .clicked();
        });
        if let Some(i) = ziel.or(zu) {
            self.reiter_wechseln(i);
        }
        if zu.is_some() && zu == Some(self.mehr.reiter.jetzt) && !self.frage_offen() {
            self.vorhaben(Vorhaben::ReiterZu);
        }
        if neu {
            self.reiter_neu();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zwei_plaene_bleiben_getrennt() {
        let mut app = ElektroCadApp::neu();
        app.neues_blatt();
        app.neu_berechnen();
        let (n, blatt) = (app.projekt.blaetter.len(), app.blatt);
        app.reiter_neu();
        assert_eq!(app.projekt.blaetter.len(), 1);
        assert!(!app.datei.ungespeichert);
        assert!(!app.verlauf.kann_zurueck(), "eigene Schritte");
        app.reiter_wechseln(0);
        assert_eq!((app.projekt.blaetter.len(), app.blatt), (n, blatt));
        assert!(app.datei.ungespeichert);
        app.rueckgaengig(false);
        assert_eq!(app.projekt.blaetter.len(), n - 1);
        // Schließen zeigt den anderen Plan
        app.reiter_schliessen();
        assert_eq!(app.projekt.blaetter.len(), 1);
        app.reiter_schliessen();
        assert_eq!(app.mehr.reiter.plaene.len(), 1, "einer bleibt immer");
    }

    #[test]
    fn beenden_fragt_nach_jedem_plan() {
        let mut app = ElektroCadApp::neu();
        app.neues_blatt();
        app.neu_berechnen();
        app.reiter_neu();
        // Der gezeigte Plan ist leer, aber der andere hat Änderungen
        assert!(app.schliessen_aufhalten());
        assert_eq!(app.mehr.reiter.jetzt, 0);
        assert_eq!(app.datei.frage, Some(Vorhaben::Beenden));
        app.datei.frage = None;
        app.ausfuehren(Vorhaben::Beenden);
        assert!(app.datei.beenden);
        assert!(!app.schliessen_aufhalten());
        app.beenden_abbrechen();
        assert!(app.schliessen_aufhalten());
    }
}
