//! Stückliste: Hersteller und Artikel direkt einer Position zuweisen.
//! So kann man erst mit neutralen Symbolen zeichnen und am Ende bestellen.

use std::collections::BTreeSet;

use super::*;
use ecad_core::Artikel;
use ecad_core::stueckliste::Position;
use ecad_lib::Eintrag;

#[derive(Default)]
pub(crate) struct ArtikelWahl {
    /// Kennzeichen der gewählten Position
    pub geraete: Vec<String>,
    pub entwurf: Artikel,
    suche: String,
    treffer: Vec<Eintrag>,
}

impl ElektroCadApp {
    pub(crate) fn position_waehlen(&mut self, p: &Position) {
        self.mehr.artikel = ArtikelWahl {
            geraete: p.kennzeichen.clone(),
            entwurf: p.artikel.clone().unwrap_or_default(),
            ..Default::default()
        };
    }

    /// Unter der Tabelle: Artikel für die angeklickte Position.
    pub(crate) fn artikel_zuweisen_zeigen(&mut self, ui: &mut egui::Ui) {
        let w = &mut self.mehr.artikel;
        if w.geraete.is_empty() {
            ui.weak("Zeile anklicken: Hersteller und Artikel eintragen.");
            return;
        }
        ui.strong(format!("Artikel für {}", w.geraete.join(", ")));
        let mut suchen = false;
        ui.horizontal(|ui| {
            ui.label("Aus Datenbank");
            let f = egui::TextEdit::singleline(&mut w.suche).hint_text("Suchen, z. B. Schütz 24 V");
            suchen = ui.add(f).changed();
        });
        if suchen && let Some(db) = &self.db {
            let s = ecad_lib::Suche {
                text: w.suche.clone(),
                grenze: 6,
                ..Default::default()
            };
            w.treffer = if w.suche.trim().is_empty() {
                Vec::new()
            } else {
                db.suchen_mit(&s).map(|t| t.liste).unwrap_or_default()
            };
        }
        for e in &w.treffer {
            let t = format!("{} {} {}", e.hersteller, e.artikelnummer, e.bezeichnung);
            if ui.selectable_label(false, t).clicked() {
                w.entwurf = bauteil_suche::artikel(e);
            }
        }
        egui::Grid::new("artikel_entwurf")
            .num_columns(2)
            .show(ui, |ui| {
                for (name, text) in [
                    ("Bezeichnung", &mut w.entwurf.bezeichnung),
                    ("Hersteller", &mut w.entwurf.hersteller),
                    ("Artikelnr.", &mut w.entwurf.artikelnummer),
                ] {
                    ui.label(name);
                    ui.add(egui::TextEdit::singleline(text).desired_width(320.0));
                    ui.end_row();
                }
            });
        ui.horizontal(|ui| {
            let n = self.mehr.artikel.geraete.len();
            let ok = !self.mehr.artikel.entwurf.bezeichnung.trim().is_empty();
            let text = format!("Für {n} Teile übernehmen");
            if ui
                .add_enabled(ok, egui::Button::new(text))
                .on_disabled_hover_text("Bezeichnung fehlt")
                .clicked()
            {
                self.artikel_uebernehmen(true);
            }
            if ui.button("Artikel entfernen").clicked() {
                self.artikel_uebernehmen(false);
            }
        });
    }

    /// Artikel an alle Teile der gewählten Geräte schreiben (oder wegnehmen).
    pub(crate) fn artikel_uebernehmen(&mut self, setzen: bool) {
        let namen: BTreeSet<&String> = self.mehr.artikel.geraete.iter().collect();
        let mut ids: Vec<Id> = Vec::new();
        for g in &namen {
            let teile = self.projekt.blaetter.iter().flat_map(|b| &b.bauteile);
            let teile: Vec<_> = teile.filter(|t| t.kennzeichen == **g).collect();
            // Der Artikel steht einmal je Gerät. Alte Einträge an anderen Teilen gehen weg
            let halter = teile.iter().find(|t| t.artikel.is_some()).or(teile.first());
            ids.extend(halter.map(|t| t.id));
        }
        let artikel = setzen.then(|| self.mehr.artikel.entwurf.clone());
        self.verlauf.merken(&self.projekt);
        for t in self
            .projekt
            .blaetter
            .iter_mut()
            .flat_map(|b| &mut b.bauteile)
        {
            if namen.contains(&t.kennzeichen) {
                t.artikel = if ids.contains(&t.id) {
                    artikel.clone()
                } else {
                    None
                };
            }
        }
        self.geaendert = true;
        self.mehr.artikel = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hersteller_fuer_eine_position() {
        let mut app = ElektroCadApp::neu();
        let liste = ecad_core::stueckliste::stueckliste(&app.projekt);
        let p = liste.iter().find(|p| p.artikel.is_none()).unwrap();
        app.position_waehlen(p);
        app.mehr.artikel.entwurf = Artikel {
            bezeichnung: "Test".into(),
            hersteller: "Muster".into(),
            artikelnummer: "4711".into(),
            ..Default::default()
        };
        app.artikel_uebernehmen(true);
        let neu = ecad_core::stueckliste::stueckliste(&app.projekt);
        let q = neu
            .iter()
            .find(|q| {
                q.artikel
                    .as_ref()
                    .is_some_and(|a| a.artikelnummer == "4711")
            })
            .unwrap();
        assert_eq!(q.kennzeichen, p.kennzeichen);
        app.rueckgaengig(false);
        assert_eq!(
            ecad_core::stueckliste::stueckliste(&app.projekt).len(),
            liste.len()
        );
    }
}
