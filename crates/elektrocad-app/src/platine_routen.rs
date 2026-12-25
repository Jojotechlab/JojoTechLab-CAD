//! Werkzeuge Leiterbahn und Via auf der Platinen-Fläche (Etappe P4).
//!
//! Leiterbahn:
//! - Klick auf ein Pad (oder Via/Bahn) startet die Bahn, Netz kommt vom Pad
//! - jeder Klick setzt einen Knick (0°, 45°, 90°), Klick auf Pad desselben
//!   Netzes, Doppelklick oder zweiter Klick auf den letzten Knick beendet, Esc bricht ab, Rücktaste nimmt den letzten Knick weg
//! - V: Via setzen und auf die andere Lage wechseln, L: Lage wechseln
//!
//! Auswahl: Klick auf Bahn/Via markiert, Entf löscht.

use eframe::egui;

use ecad_core::{Kupferlage, Laenge, Leiterbahn, Punkt};
use modul_platine::kupfer::winkel45;
use modul_platine::routen::{anschluss_bei, bahn_bei, bahn_setzen, via_bei, via_setzen};

/// Werkzeug auf der Platine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlatinenWerkzeug {
    #[default]
    Auswahl,
    Leiterbahn,
    Via,
}

/// Zustand beim Routen.
#[derive(Default)]
pub struct Routen {
    pub werkzeug: PlatinenWerkzeug,
    /// Aktive Kupferlage
    pub lage: Kupferlage,
    /// Bahn, die gerade gezeichnet wird: Netz und Knickpunkte
    pub laufend: Option<(String, Vec<Punkt>)>,
    /// Markierte Bahn / markiertes Via
    pub bahn: Option<usize>,
    pub via: Option<usize>,
    /// Hinweis für die Statuszeile
    pub meldung: Option<String>,
}

impl super::ElektroCadApp {
    /// Klick mit Werkzeug Leiterbahn oder Via. `p` = Maus in mm (schon im Raster).
    pub(crate) fn platine_routen_klick(&mut self, p: Punkt, doppel: bool) {
        let r = &self.platinen.flaeche.routen;
        let (werkzeug, lage) = (r.werkzeug, r.lage);
        let Some(platine) = self.projekt.platine.as_ref() else {
            return;
        };
        match werkzeug {
            PlatinenWerkzeug::Auswahl => {}
            PlatinenWerkzeug::Via => {
                let netz = Kupferlage::alle(platine.lagen)
                    .into_iter()
                    .find_map(|l| anschluss_bei(platine, p, l));
                match netz {
                    Some((n, _)) if !n.is_empty() => {
                        self.verlauf.merken(&self.projekt);
                        if let Some(pl) = self.projekt.platine.as_mut() {
                            via_setzen(pl, &n, p);
                        }
                        self.geaendert = true;
                        self.platinen.flaeche.routen.meldung = None;
                    }
                    _ => self.routen_meldung("Via auf eine Bahn oder ein Pad setzen (Netz fehlt)"),
                }
            }
            PlatinenWerkzeug::Leiterbahn => {
                let ziel = anschluss_bei(platine, p, lage);
                let laufend = self.platinen.flaeche.routen.laufend.take();
                match laufend {
                    None => match ziel {
                        Some((netz, start)) if !netz.is_empty() => {
                            self.platinen.flaeche.routen.laufend = Some((netz, vec![start]));
                            self.platinen.flaeche.routen.meldung = None;
                        }
                        _ => self.routen_meldung("Leiterbahn an einem Pad mit Netz beginnen"),
                    },
                    Some((netz, mut punkte)) => {
                        let letzter = *punkte.last().unwrap_or(&p);
                        match ziel {
                            // Pad/Bahn desselben Netzes: dorthin und fertig
                            Some((n, q)) if n == netz && q != letzter => {
                                let knick = winkel45(letzter, q);
                                if knick != q {
                                    punkte.push(knick);
                                }
                                punkte.push(q);
                                self.bahn_speichern(&netz, lage, &punkte);
                                return;
                            }
                            Some((n, _)) if !n.is_empty() && n != netz => {
                                self.platinen.flaeche.routen.laufend = Some((netz, punkte));
                                self.routen_meldung(&format!(
                                    "Anderes Netz ({n}): hier nicht anschließen"
                                ));
                                return;
                            }
                            _ => {}
                        }
                        let knick = winkel45(letzter, p);
                        // Zweiter Klick auf denselben Punkt beendet auch (wie Doppelklick)
                        let gleich = knick == letzter && punkte.len() >= 2;
                        if !gleich {
                            punkte.push(knick);
                        }
                        if doppel || gleich {
                            self.bahn_speichern(&netz, lage, &punkte);
                        } else {
                            self.platinen.flaeche.routen.laufend = Some((netz, punkte));
                        }
                    }
                }
            }
        }
    }

    fn routen_meldung(&mut self, text: &str) {
        self.platinen.flaeche.routen.meldung = Some(text.to_string());
    }

    /// Fertige Bahn speichern (ein Rückgängig-Schritt).
    fn bahn_speichern(&mut self, netz: &str, lage: Kupferlage, punkte: &[Punkt]) {
        self.verlauf.merken(&self.projekt);
        if let Some(pl) = self.projekt.platine.as_mut() {
            bahn_setzen(pl, netz, lage, punkte);
        }
        self.platinen.flaeche.routen.laufend = None;
        self.geaendert = true;
    }

    /// Im Werkzeug Auswahl: Bahn oder Via unter der Maus markieren.
    /// `true`, wenn etwas getroffen wurde.
    pub(crate) fn platine_kupfer_waehlen(&mut self, p: Punkt) -> bool {
        let Some(pl) = self.projekt.platine.as_ref() else {
            return false;
        };
        let r = &mut self.platinen.flaeche.routen;
        r.via = via_bei(pl, p, 0.1);
        r.bahn = if r.via.is_none() {
            bahn_bei(pl, p, 0.1)
        } else {
            None
        };
        r.via.is_some() || r.bahn.is_some()
    }

    /// Tasten beim Routen. `true` = Taste verbraucht.
    pub(crate) fn platine_routen_tasten(&mut self, ui: &egui::Ui) -> bool {
        let (esc, enter, zurueck, v, l, entf) = ui.input(|i| {
            let k = |t| i.key_pressed(t);
            (
                k(egui::Key::Escape),
                k(egui::Key::Enter),
                k(egui::Key::Backspace),
                k(egui::Key::V),
                k(egui::Key::L),
                k(egui::Key::Delete),
            )
        });
        let lagen = self.projekt.platine.as_ref().map(|p| p.lagen).unwrap_or(2);
        let r = &mut self.platinen.flaeche.routen;
        if l && r.laufend.is_none() {
            r.lage = r.lage.andere(lagen);
            return true;
        }
        if let Some((netz, punkte)) = r.laufend.clone() {
            if esc {
                r.laufend = None;
                return true;
            }
            if zurueck {
                let mut p = punkte;
                p.pop();
                r.laufend = (!p.is_empty()).then_some((netz, p));
                return true;
            }
            if enter {
                let lage = r.lage;
                self.bahn_speichern(&netz, lage, &punkte);
                return true;
            }
            if (v || l) && lagen > 1 {
                // Bis hier speichern, Via setzen, auf der anderen Lage weiter
                let lage = r.lage;
                let ende = *punkte.last().unwrap_or(&Punkt::default());
                self.verlauf.merken(&self.projekt);
                if let Some(pl) = self.projekt.platine.as_mut() {
                    bahn_setzen(pl, &netz, lage, &punkte);
                    via_setzen(pl, &netz, ende);
                }
                let r = &mut self.platinen.flaeche.routen;
                r.lage = lage.andere(lagen);
                r.laufend = Some((netz, vec![ende]));
                self.geaendert = true;
                return true;
            }
            return false;
        }
        if entf && (r.bahn.is_some() || r.via.is_some()) {
            let (b, v) = (r.bahn.take(), r.via.take());
            self.verlauf.merken(&self.projekt);
            if let Some(pl) = self.projekt.platine.as_mut() {
                if let Some(i) = b.filter(|i| *i < pl.bahnen.len()) {
                    pl.bahnen.remove(i);
                }
                if let Some(i) = v.filter(|i| *i < pl.vias.len()) {
                    pl.vias.remove(i);
                }
            }
            self.geaendert = true;
            return true;
        }
        if esc {
            r.bahn = None;
            r.via = None;
            r.werkzeug = PlatinenWerkzeug::Auswahl;
            return true;
        }
        false
    }

    /// Vorschau der laufenden Bahn bis zur Maus.
    pub(crate) fn routen_vorschau(&self, maus: Option<Punkt>) -> Option<Leiterbahn> {
        let r = &self.platinen.flaeche.routen;
        let (netz, punkte) = r.laufend.as_ref()?;
        let mut p = punkte.clone();
        if let (Some(m), Some(letzter)) = (maus, punkte.last()) {
            p.push(winkel45(*letzter, m));
        }
        let breite = self
            .projekt
            .platine
            .as_ref()
            .map(|pl| pl.regeln.breite_fuer(netz))
            .unwrap_or(Laenge::mm_f(0.25));
        Some(Leiterbahn {
            netz: netz.clone(),
            lage: r.lage,
            breite,
            punkte: p,
        })
    }
}
