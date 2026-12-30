//! Fenster "Suchen & Ersetzen" (Strg+F).

use std::collections::BTreeSet;

use super::*;
use ecad_core::suchen::{Fund, Ort, Suche, ersetzen, suchen};

const ORTE: [Ort; 7] = [
    Ort::Kennzeichen,
    Ort::Wert,
    Ort::Funktion,
    Ort::Leitungsnummer,
    Ort::Text,
    Ort::Raum,
    Ort::Blattname,
];

pub(crate) struct SuchenFenster {
    pub offen: bool,
    suche: Suche,
    neu: String,
    orte: BTreeSet<Ort>,
    meldung: Option<String>,
}

impl Default for SuchenFenster {
    fn default() -> Self {
        SuchenFenster {
            offen: false,
            suche: Suche::default(),
            neu: String::new(),
            orte: BTreeSet::from(ORTE),
            meldung: None,
        }
    }
}

impl ElektroCadApp {
    pub(crate) fn suchen_fenster(&mut self, ctx: &egui::Context) {
        if !self.mehr.suchen.offen {
            return;
        }
        let mut offen = true;
        egui::Window::new("Suchen & Ersetzen")
            .open(&mut offen)
            .default_width(420.0)
            .default_pos([420.0, 130.0])
            .show(ctx, |ui| self.suchen_zeigen(ui));
        self.mehr.suchen.offen = offen;
    }

    fn suchen_zeigen(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.mehr.suchen;
        egui::Grid::new("suchen").num_columns(2).show(ui, |ui| {
            ui.label("Suchen");
            ui.text_edit_singleline(&mut s.suche.text);
            ui.end_row();
            ui.label("Ersetzen durch");
            ui.text_edit_singleline(&mut s.neu);
            ui.end_row();
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.suche.ganz, "Nur ganze Texte");
            ui.checkbox(&mut s.suche.genau, "Groß/klein beachten");
        });
        ui.horizontal_wrapped(|ui| {
            for o in ORTE {
                let mut an = s.orte.contains(&o);
                if ui.checkbox(&mut an, o.name()).changed() {
                    if an {
                        s.orte.insert(o);
                    } else {
                        s.orte.remove(&o);
                    }
                }
            }
        });
        let funde: Vec<Fund> = suchen(&self.projekt, &s.suche)
            .into_iter()
            .filter(|f| s.orte.contains(&f.ort))
            .collect();
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(format!("{} Treffer", funde.len()));
            let knopf = ui.add_enabled(!funde.is_empty(), egui::Button::new("Alle ersetzen"));
            if knopf.clicked() {
                self.alle_ersetzen();
            }
        });
        if let Some(m) = &self.mehr.suchen.meldung {
            ui.label(m);
        }
        let hoehe = ui.text_style_height(&egui::TextStyle::Body);
        let mut ziel = None;
        egui::ScrollArea::vertical().max_height(300.0).show_rows(
            ui,
            hoehe,
            funde.len(),
            |ui, zeilen| {
                for f in &funde[zeilen] {
                    let nr = self.projekt.blatt_nummer(f.blatt).unwrap_or(0);
                    let kurz = f.text.lines().next().unwrap_or("");
                    let text = format!("Blatt {nr}  {}: {kurz}", f.ort.name());
                    if ui.link(text).clicked() {
                        ziel = Some(f.clone());
                    }
                }
            },
        );
        if let Some(f) = ziel {
            self.zum_objekt(f.blatt, f.objekt);
        }
    }

    fn alle_ersetzen(&mut self) {
        let vorher = self.projekt.clone();
        let s = &mut self.mehr.suchen;
        s.meldung = Some(
            match ersetzen(&mut self.projekt, &s.suche, &s.neu, &s.orte) {
                Ok(n) => {
                    self.verlauf.merken(&vorher);
                    self.geaendert = true;
                    format!("{n} Stellen ersetzt. Zurück mit Strg+Z.")
                }
                Err(e) => format!("Nichts geändert: {e}"),
            },
        );
    }

    /// Blatt zeigen, Objekt markieren und in die Mitte holen.
    pub(crate) fn zum_objekt(&mut self, blatt: Id, objekt: Id) {
        self.blatt_wechseln(blatt);
        let Some(b) = self.projekt.blatt(blatt) else {
            return;
        };
        let (t, p) = if let Some(t) = b.bauteile.iter().find(|t| t.id == objekt) {
            (Treffer::Bauteil(objekt), t.lage.position)
        } else if let Some(l) = b.leitungen.iter().find(|l| l.id == objekt) {
            (Treffer::Leitung(objekt), l.punkte[0])
        } else if let Some(t) = b.texte.iter().find(|t| t.id == objekt) {
            (Treffer::Text(objekt), t.position)
        } else if let Some(r) = b.raeume.iter().find(|r| r.id == objekt) {
            (Treffer::Raum(objekt), r.min)
        } else {
            return;
        };
        self.werkzeug = "Auswahl";
        self.auswahl = Some(t);
        self.auswahl_geaendert();
        let q = self.ansicht.zu_bild(p);
        self.ansicht.verschieben(-q.x, -q.y);
    }
}
