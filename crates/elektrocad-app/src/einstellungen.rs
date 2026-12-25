//! Einstellungen (Blatt, Vorlage, Schriftfeld, Variablen, Potenziale, Platine):
//! Änderungen erkennen, damit sie als "geändert" gelten und rückgängig gehen.
//!
//! Die Eingabefelder schreiben direkt ins Projekt. Deshalb wird vorher ein
//! kleines Abbild gemacht und danach verglichen: so kann kein Feld vergessen werden.

use std::collections::BTreeMap;

use ecad_core::{Blattformat, Formblatt, Id, Potenzial, Projekt, Punkt, Schiene, Schriftfeld};
use eframe::egui;

use crate::ElektroCadApp;

/// Einstellungen eines Blatts (ohne Bauteile und Leitungen).
#[derive(Clone, PartialEq)]
struct BlattTeil {
    name: String,
    beschreibung: String,
    massstab: Option<u32>,
    schienen: Vec<Schiene>,
}

/// Abbild aller Einstellungen im Bereich "Blatt".
#[derive(Clone, PartialEq)]
pub(crate) struct Einstellungen {
    format: Blattformat,
    schriftfeld: Schriftfeld,
    variablen: BTreeMap<String, String>,
    potenziale: Vec<Potenzial>,
    /// Eigene Vorlage je Blatt ("gilt für alle" ändert sie auf allen Blättern)
    vorlagen: Vec<(Id, Option<Blattformat>, Option<Formblatt>)>,
    /// Gezeichnetes Formblatt des Projekts
    formblatt: Option<Formblatt>,
    /// Das gezeigte Blatt
    blatt: Id,
    teil: Option<BlattTeil>,
}

impl Einstellungen {
    pub(crate) fn von(p: &Projekt, blatt: Id) -> Self {
        Einstellungen {
            format: p.blattformat,
            schriftfeld: p.schriftfeld.clone(),
            variablen: p.variablen.clone(),
            potenziale: p.potenziale.clone(),
            vorlagen: p
                .blaetter
                .iter()
                .map(|b| (b.id, b.vorlage, b.formblatt.clone()))
                .collect(),
            formblatt: p.formblatt.clone(),
            blatt,
            teil: p.blatt(blatt).map(|b| BlattTeil {
                name: b.name.clone(),
                beschreibung: b.beschreibung.clone(),
                massstab: b.massstab,
                schienen: b.schienen.clone(),
            }),
        }
    }

    /// Diese Einstellungen wieder ins Projekt schreiben.
    fn zurueck(self, p: &mut Projekt) {
        p.blattformat = self.format;
        p.schriftfeld = self.schriftfeld;
        p.variablen = self.variablen;
        p.potenziale = self.potenziale;
        p.formblatt = self.formblatt;
        for (b, (id, vorlage, formblatt)) in p.blaetter.iter_mut().zip(self.vorlagen) {
            debug_assert_eq!(b.id, id);
            b.vorlage = vorlage;
            b.formblatt = formblatt;
        }
        if let Some(t) = self.teil
            && let Some(b) = p.blaetter.iter_mut().find(|b| b.id == self.blatt)
        {
            b.name = t.name;
            b.beschreibung = t.beschreibung;
            b.massstab = t.massstab;
            b.schienen = t.schienen;
        }
    }
}

/// Auswahl der Blätter und Größe der Platine.
pub(crate) type PlatinenStand = Option<(Vec<Id>, (Punkt, Punkt))>;

pub(crate) fn platinen_stand(p: &Projekt) -> PlatinenStand {
    p.platine.as_ref().map(|x| (x.blaetter.clone(), x.umriss))
}

impl ElektroCadApp {
    /// Feld, in dem gerade getippt oder gezogen wird.
    pub(crate) fn aktives_feld(ctx: &egui::Context) -> Option<egui::Id> {
        ctx.memory(|m| m.focused()).or_else(|| ctx.dragged_id())
    }

    /// Nach den Blatt-Einstellungen aufrufen: `vorher` = Abbild davor.
    pub(crate) fn einstellungen_pruefen(&mut self, ctx: &egui::Context, vorher: Einstellungen) {
        let feld = Self::aktives_feld(ctx);
        let ganz = self.vor_vorlage.take();
        if vorher != Einstellungen::von(&self.projekt, vorher.blatt) {
            self.einstellung_geaendert(feld, |p| {
                // Neue Vorlage ändert Schienen und Leitungen auf allen Blättern
                if let Some(g) = ganz {
                    *p = g;
                }
                vorher.zurueck(p);
            });
        } else if feld != self.einstellung_feld {
            self.einstellung_feld = None;
        }
    }

    /// Nach den Platinen-Einstellungen aufrufen.
    pub(crate) fn platine_pruefen(&mut self, ctx: &egui::Context, vorher: PlatinenStand) {
        if vorher != platinen_stand(&self.projekt) {
            self.einstellung_geaendert(Self::aktives_feld(ctx), |p| {
                if let (Some(x), Some((blaetter, umriss))) = (&mut p.platine, vorher) {
                    x.blaetter = blaetter;
                    x.umriss = umriss;
                }
            });
        }
    }

    /// Projekt gilt als geändert. Rückgängig: ein Schritt pro Feld,
    /// nicht einer pro Buchstabe. `zurueck` stellt den alten Stand her.
    pub(crate) fn einstellung_geaendert(
        &mut self,
        feld: Option<egui::Id>,
        zurueck: impl FnOnce(&mut Projekt),
    ) {
        if feld.is_none() || feld != self.einstellung_feld {
            let mut alt = self.projekt.clone();
            zurueck(&mut alt);
            self.verlauf.merken(&alt);
        }
        self.einstellung_feld = feld;
        self.geaendert = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schriftfeld_tippen_gilt_als_geaendert() {
        let mut app = ElektroCadApp::neu();
        assert!(!app.datei.ungespeichert);
        let alt = app.projekt.clone();
        let feld = Some(egui::Id::new("titel"));
        for text in ["H", "Ha", "Haus"] {
            let v = Einstellungen::von(&app.projekt, app.blatt);
            app.projekt.schriftfeld.titel = text.into();
            app.einstellung_geaendert(feld, |p| v.zurueck(p));
        }
        app.neu_berechnen();
        assert!(app.datei.ungespeichert);
        // Drei Buchstaben, ein Schritt zurück
        app.rueckgaengig(false);
        assert_eq!(app.projekt, alt);
        assert!(!app.verlauf.kann_zurueck());
    }

    #[test]
    fn jede_einstellung_wird_erkannt_und_geht_zurueck() {
        type Aendern = fn(&mut Projekt, Id);
        let faelle: [Aendern; 9] = [
            |p, _| p.schriftfeld.firma = "x".into(),
            |p, _| {
                p.variablen.insert("kunde".into(), "x".into());
            },
            |p, _| p.potenziale[0].farbe = ecad_core::Farbe(1, 2, 3),
            |p, b| p.blatt_umbenennen(b, "x").unwrap(),
            |p, b| p.vorlage_umschalten(b, false).unwrap(),
            |p, _| p.blaetter[0].beschreibung = "x".into(),
            |p, _| p.blaetter[0].massstab = Some(50),
            |p, b| {
                p.schiene_setzen(b, "L1", ecad_core::Laenge::mm(33))
                    .unwrap();
            },
            |p, b| {
                let f = ecad_core::Blattformat::neu(ecad_core::Papier::A3, false, 5, 5).unwrap();
                p.vorlage_setzen(b, f, true).unwrap();
            },
        ];
        for (i, aendern) in faelle.into_iter().enumerate() {
            let mut p = ElektroCadApp::neu().projekt;
            let blatt = p.blaetter[0].id;
            let v = Einstellungen::von(&p, blatt);
            aendern(&mut p, blatt);
            assert!(v != Einstellungen::von(&p, blatt), "Fall {i}");
            v.clone().zurueck(&mut p);
            assert!(v == Einstellungen::von(&p, blatt), "Fall {i}");
        }
    }

    #[test]
    fn neues_blatt_gilt_als_geaendert() {
        let mut app = ElektroCadApp::neu();
        let anzahl = app.projekt.blaetter.len();
        app.neues_blatt();
        assert!(app.datei.ungespeichert);
        assert_eq!(app.projekt.blaetter.len(), anzahl + 1);
        app.rueckgaengig(false);
        assert_eq!(app.projekt.blaetter.len(), anzahl);
        assert!(app.projekt.blatt(app.blatt).is_some());
    }

    /// Projekt A3, nur das gezeigte Blatt A4: das neue Blatt wird auch A4.
    #[test]
    fn neues_blatt_uebernimmt_das_papier() {
        let mut app = ElektroCadApp::neu();
        let a4 = Blattformat::a4_quer();
        assert_ne!(app.projekt.blattformat, a4);
        app.projekt.vorlage_setzen(app.blatt, a4, false).unwrap();
        app.neues_blatt();
        assert_eq!(app.projekt.format_von(app.blatt), a4);
    }

    #[test]
    fn vorlage_wechseln_geht_ganz_zurueck() {
        let mut app = ElektroCadApp::neu();
        let alt = app.projekt.clone();
        let v = Einstellungen::von(&app.projekt, app.blatt);
        app.vor_vorlage = Some(app.projekt.clone());
        let f = Blattformat::neu(ecad_core::Papier::A4, false, 5, 8).unwrap();
        app.projekt.vorlage_setzen(app.blatt, f, true).unwrap();
        app.einstellungen_pruefen(&egui::Context::default(), v);
        assert!(app.projekt != alt);
        app.rueckgaengig(false);
        assert_eq!(app.projekt, alt);
    }
}
