//! Projektbaum links: Blätter wählen, anlegen, kopieren, sortieren, löschen.
//!
//! ```text
//!  Blätter               [+ Neues Blatt]
//!  [⏶] [⏷] [Kopieren] [Löschen]           gilt für das gezeigte Blatt
//!  1  Motor
//!  2  Steuerung    Rechtsklick = Menü, mit der Maus ziehen = sortieren
//! ```

use super::*;
use crate::zeilen::finger;
use modul_schrank::querverweise::{Stand, uebersicht};

/// Was mit einem Blatt passieren soll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlattTun {
    Zeigen(Id),
    /// Name, Papier und Schriftfeld im Bereich "Blatt" zeigen
    Einstellen(Id),
    Kopieren(Id),
    Loeschen(Id),
    /// Als Blatt Nummer … (ab 1)
    Schieben(Id, usize),
}

/// Dieses Blatt wird gerade mit der Maus gezogen.
struct GezogenesBlatt(Id);

/// Knöpfe für Blatt Nummer `nr` von `anzahl`. Im Rechtsklick-Menü mit ganzem Text.
fn blatt_knoepfe(
    ui: &mut egui::Ui,
    (id, nr, anzahl): (Id, usize, usize),
    menue: bool,
) -> Option<BlattTun> {
    let mut tun = None;
    let mut knopf = |text: &str, an: bool, tipp: &str, t: BlattTun| {
        let r = ui.add_enabled(an, egui::Button::new(text));
        if r.on_hover_text(tipp).clicked() {
            tun = Some(t);
        }
    };
    let (hoch, runter) = match menue {
        true => ("⏶ Nach oben", "⏷ Nach unten"),
        false => ("⏶", "⏷"),
    };
    let schieben = |nr| BlattTun::Schieben(id, nr);
    knopf(
        hoch,
        nr > 1,
        "Blatt eine Stelle nach oben",
        schieben(nr - 1),
    );
    knopf(
        runter,
        nr < anzahl,
        "Blatt eine Stelle nach unten",
        schieben(nr + 1),
    );
    knopf(
        "Kopieren",
        true,
        "Blatt mit allem kopieren. Die Geräte bekommen neue Kennzeichen.",
        BlattTun::Kopieren(id),
    );
    knopf(
        "Löschen",
        anzahl > 1,
        "Blatt mit allem löschen. Zurück mit Strg+Z.",
        BlattTun::Loeschen(id),
    );
    tun
}

/// Wie viele Verweise von Hand passen nicht (mehr) zum Plan?
fn abweichende(projekt: &Projekt) -> usize {
    let alle = uebersicht(projekt).into_iter();
    alle.filter(|q| q.stand == Stand::Abweichend).count()
}

impl ElektroCadApp {
    pub(crate) fn projektbaum(&mut self, ui: &mut egui::Ui) {
        ui.heading("📁 Projekt");
        ui.label(&self.projekt.name);
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Blätter");
            if ui.button("+ Neues Blatt").clicked() {
                self.neues_blatt();
            }
        });
        let anzahl = self.projekt.blaetter.len();
        let mut tun = None;
        if let Some(nr) = self.projekt.blatt_nummer(self.blatt) {
            ui.horizontal_wrapped(|ui| {
                tun = blatt_knoepfe(ui, (self.blatt, nr, anzahl), false);
            });
        }
        let mut zeilen = Vec::with_capacity(anzahl);
        for (i, blatt) in self.projekt.blaetter.iter().enumerate() {
            let aktiv = blatt.id == self.blatt;
            let titel = format!("{}  {}", i + 1, blatt.name);
            let zeile = ui
                .selectable_label(aktiv, titel)
                .interact(Sense::click_and_drag());
            zeile.dnd_set_drag_payload(GezogenesBlatt(blatt.id));
            if zeile.clicked() {
                tun = Some(BlattTun::Zeigen(blatt.id));
            }
            zeile.context_menu(|ui| {
                ui.strong(format!("Blatt {}", i + 1));
                if ui.button("Name und Papier …").clicked() {
                    tun = Some(BlattTun::Einstellen(blatt.id));
                }
                let gewaehlt = blatt_knoepfe(ui, (blatt.id, i + 1, anzahl), true);
                tun = gewaehlt.or(tun);
                if tun.is_some() {
                    ui.close();
                }
            });
            zeilen.push(zeile.rect);
            if aktiv {
                ui.indent(blatt.id.0, |ui| {
                    let teile = &blatt.bauteile;
                    self.zeilen[1].zeigen(
                        ui,
                        teile.len(),
                        |i| finger((&teile[i].kennzeichen, &teile[i].symbol)),
                        |ui, i| {
                            ui.label(format!("{}  ({})", teile[i].kennzeichen, teile[i].symbol))
                        },
                    );
                    ui.weak(format!(
                        "{} Leitungen, {} Schienen",
                        blatt.leitungen.len(),
                        blatt.schienen.len()
                    ));
                });
            }
        }
        tun = self.blatt_gezogen(ui, &zeilen).or(tun);
        if let Some(tun) = tun {
            self.blatt_tun(tun);
        }
        ui.separator();
        ui.weak("Bild auf / Bild ab: Blatt wechseln");
        ui.weak("Ziehen = sortieren, Rechtsklick = Menü");
    }

    /// Blatt wird mit der Maus gezogen: Linie zeigen, wo es landet, und beim
    /// Loslassen dorthin schieben. `zeilen` = Rechtecke der Blattnamen.
    fn blatt_gezogen(&self, ui: &egui::Ui, zeilen: &[Rect]) -> Option<BlattTun> {
        let zug = egui::DragAndDrop::payload::<GezogenesBlatt>(ui.ctx())?;
        let maus = ui.ctx().pointer_interact_pos()?;
        let breite = ui.max_rect().x_range();
        let alt = self.projekt.blatt_nummer(zug.0)?;
        if !breite.contains(maus.x) {
            return None; // außerhalb der Leiste: nichts tun
        }
        // Hinter so viele Blätter kommt es
        let davor = zeilen.iter().filter(|z| z.center().y < maus.y).count();
        let y = match zeilen.get(davor) {
            Some(z) => z.top() - 1.0,
            None => zeilen.last()?.bottom() + 1.0,
        };
        let strich = Stroke::new(2.0_f32, ui.visuals().selection.bg_fill);
        ui.painter().hline(breite, y, strich);
        // Weiter unten rückt alles eins auf, weil das Blatt vorher weggeht
        let neu = if davor >= alt { davor } else { davor + 1 };
        ui.input(|i| i.pointer.any_released())
            .then_some(BlattTun::Schieben(zug.0, neu))
    }

    fn blatt_tun(&mut self, tun: BlattTun) {
        match tun {
            BlattTun::Zeigen(id) => self.blatt_wechseln(id),
            BlattTun::Einstellen(id) => {
                self.blatt_wechseln(id);
                self.bereich = Some(seitenleiste::Bereich::Blatt);
            }
            BlattTun::Kopieren(id) => self.blatt_kopieren(id),
            BlattTun::Loeschen(id) => self.blatt_loeschen(id),
            BlattTun::Schieben(id, nr) => self.blatt_schieben(id, nr),
        }
    }

    /// Neues Blatt am Ende anlegen und zeigen.
    pub(crate) fn neues_blatt(&mut self) {
        self.verlauf.merken(&self.projekt);
        let nr = self.projekt.blaetter.len() + 1;
        // Gleiches Papier und Formblatt wie das gezeigte Blatt
        let vorbild = self
            .projekt
            .blatt(self.blatt)
            .map(|b| (b.vorlage, b.formblatt.clone()));
        let id = self.projekt.blatt_anlegen(format!("Blatt {nr}"));
        if let (Some(neu), Some((vorlage, formblatt))) = (self.projekt.blaetter.last_mut(), vorbild)
        {
            neu.vorlage = vorlage;
            neu.formblatt = formblatt;
        }
        self.geaendert = true;
        self.blatt_wechseln(id);
    }

    /// Blatt mit allem kopieren und die Kopie zeigen.
    pub(crate) fn blatt_kopieren(&mut self, id: Id) {
        self.verlauf.merken(&self.projekt);
        if let Ok(neu) = self.projekt.blatt_kopieren(id) {
            self.geaendert = true;
            self.blatt_wechseln(neu);
            let nr = self.projekt.blatt_nummer(neu).unwrap_or(1);
            self.datei.meldung = Some(format!(
                "Kopie ist Blatt {nr}. Geräte haben dort neue Kennzeichen."
            ));
        }
    }

    /// Blatt löschen und ein Nachbarblatt zeigen. Das letzte Blatt bleibt.
    pub(crate) fn blatt_loeschen(&mut self, id: Id) {
        let nachbar = [1, -1]
            .into_iter()
            .find_map(|schritt| self.projekt.nachbar_blatt(id, schritt));
        let Some(nachbar) = nachbar else {
            self.datei.meldung = Some(ecad_core::Fehler::LetztesBlatt.to_string());
            return;
        };
        if id == self.blatt {
            // Angefangenes auf dem Blatt loslassen, bevor es verschwindet
            self.leitung_punkte.clear();
            self.raum_start = None;
            self.auswahl = None;
            self.blatt_wechseln(nachbar);
            self.auswahl_geaendert();
        }
        self.verlauf.merken(&self.projekt);
        if let Ok(weg) = self.projekt.blatt_loeschen(id) {
            self.geaendert = true;
            self.datei.meldung = Some(format!("Blatt „{}“ gelöscht. Zurück mit Strg+Z.", weg.name));
        }
    }

    /// Blatt an eine andere Stelle schieben (`nummer` ab 1).
    pub(crate) fn blatt_schieben(&mut self, id: Id, nummer: usize) {
        if self.projekt.blatt_nummer(id) == Some(nummer) {
            return;
        }
        let vorher = abweichende(&self.projekt);
        self.verlauf.merken(&self.projekt);
        if self.projekt.blatt_verschieben(id, nummer).is_ok() {
            self.geaendert = true;
            // Automatische Verweise stimmen sofort, von Hand geschriebene nicht
            let falsch = abweichende(&self.projekt).saturating_sub(vorher);
            self.datei.meldung = Some(match falsch {
                0 => format!("Jetzt Blatt {nummer}. Querverweise sind angepasst."),
                n => format!(
                    "Jetzt Blatt {nummer}. Achtung: {n} Querverweise von Hand stimmen nicht mehr."
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn namen(app: &ElektroCadApp) -> Vec<String> {
        let blaetter = app.projekt.blaetter.iter();
        blaetter.map(|b| b.name.clone()).collect()
    }

    #[test]
    fn kopieren_schieben_loeschen_und_zurueck() {
        let mut app = ElektroCadApp::neu();
        let start = app.projekt.clone();
        let b1 = app.projekt.blaetter[0].id;
        app.blatt_kopieren(b1);
        assert_eq!(app.projekt.blatt_nummer(app.blatt), Some(2), "Kopie zeigen");
        let kopie = app.blatt;
        assert!(app.projekt.pruefen().is_empty());
        app.blatt_schieben(kopie, 1);
        assert_eq!(app.projekt.blatt_nummer(kopie), Some(1));
        app.auswahl = Some(Treffer::Bauteil(app.projekt.blaetter[0].bauteile[0].id));
        app.blatt_loeschen(kopie);
        assert_eq!(app.blatt, b1, "Nachbar zeigen");
        assert_eq!(app.auswahl, None);
        assert_eq!(namen(&app).len(), start.blaetter.len());
        // Löschen zurück: Das Blatt ist wieder da und wird gezeigt
        app.rueckgaengig(false);
        assert_eq!(app.blatt, kopie);
        app.rueckgaengig(false);
        app.rueckgaengig(false);
        assert_eq!(app.projekt.blaetter, start.blaetter);
        assert!(app.projekt.blatt(app.blatt).is_some());
    }

    #[test]
    fn letztes_blatt_bleibt() {
        let mut app = ElektroCadApp::neu();
        while app.projekt.blaetter.len() > 1 {
            app.blatt_loeschen(app.projekt.blaetter[0].id);
            app.neu_berechnen();
        }
        let b = app.blatt;
        app.blatt_loeschen(b);
        assert_eq!(app.projekt.blaetter.len(), 1);
        assert_eq!(app.blatt, b);
        assert!(app.datei.meldung.is_some());
    }

    #[test]
    fn schieben_meldet_falsche_verweise_von_hand() {
        let mut app = ElektroCadApp::neu();
        let ids: Vec<Id> = app.projekt.blaetter.iter().map(|b| b.id).collect();
        app.blatt_schieben(ids[0], 1);
        assert!(app.datei.meldung.is_none(), "gleiche Stelle: nichts tun");
        app.blatt_schieben(ids[0], 2);
        assert!(app.datei.meldung.as_ref().unwrap().contains("angepasst"));
        app.rueckgaengig(false);
        // Verweis wie die Automatik, aber von Hand: passt nach dem Sortieren nicht mehr
        let alle = uebersicht(&app.projekt);
        let q = alle.iter().find(|q| q.auto.starts_with("1.")).unwrap();
        for b in &mut app.projekt.blaetter {
            for t in b.bauteile.iter_mut().filter(|t| t.id == q.id) {
                t.verweis = Some(q.auto.clone());
            }
            for s in b.schienen.iter_mut().filter(|s| s.id == q.id) {
                s.verweis_links = Some(q.auto.clone());
            }
        }
        app.blatt_schieben(ids[0], 2);
        assert!(app.datei.meldung.as_ref().unwrap().contains("Achtung: 1"));
    }
}
