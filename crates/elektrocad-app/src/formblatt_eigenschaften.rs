//! Eigenschaften-Leiste rechts, solange die Formblatt-Ebene an ist.

use ecad_core::formblatt::{Ausrichtung, FormElement};
use ecad_core::variablen::FESTE_VARIABLEN;

use super::*;

impl ElektroCadApp {
    /// Markiertes Teil des Formblatts bearbeiten.
    pub(crate) fn fb_eigenschaften(&mut self, ui: &mut egui::Ui) {
        ui.heading("Formblatt");
        let f = self.projekt.formblatt_oder_rahmen(self.blatt);
        let teile: Vec<FormElement> = self
            .fb
            .auswahl
            .iter()
            .filter_map(|i| f.elemente.get(*i).cloned())
            .collect();
        let Some(erstes) = teile.first() else {
            self.fb_hilfe(ui);
            return;
        };
        let mut neu = erstes.clone();
        if teile.len() > 1 {
            ui.label(format!("{} Teile markiert", teile.len()));
        } else {
            ui.strong(name(erstes));
            self.fb_text_felder(ui, &mut neu);
            lage_felder(ui, &mut neu.form);
        }
        strich_felder(ui, &mut neu, teile.len() > 1);
        self.fb_uebernehmen(ui.ctx(), erstes, neu);

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Nach vorn").clicked() {
                self.fb_reihenfolge(true);
            }
            if ui.button("Nach hinten").clicked() {
                self.fb_reihenfolge(false);
            }
            if ui.button("Duplizieren").on_hover_text("Strg+D").clicked() && self.fb_kopieren() {
                self.fb_einfuegen();
            }
            if ui.button("Löschen").on_hover_text("Entf").clicked() {
                self.fb_loeschen();
            }
        });
    }

    fn fb_hilfe(&self, ui: &mut egui::Ui) {
        let wo = if self.projekt.hat_eigene_vorlage(self.blatt) {
            "nur auf diesem Blatt"
        } else {
            "auf allen Blättern mit der Projekt-Vorlage"
        };
        ui.label(format!("Änderungen wirken {wo}."));
        ui.separator();
        ui.strong("So geht es");
        for t in [
            "Teil anklicken: hier rechts ändern.",
            "Text: {variablen} füllt das Programm auf jedem Blatt selbst aus.",
            "Leere Variablen stehen blaugrau da und fehlen später im Plan und PDF.",
            "Kopieren Strg+C, Einfügen Strg+V, zurück Strg+Z.",
        ] {
            ui.label(format!("• {t}"));
        }
        ui.weak("Firma, Titel usw. trägst du links unter 📄 Blatt ein.");
    }

    /// Text, Variable einfügen, Höhe, Ausrichtung.
    fn fb_text_felder(&mut self, ui: &mut egui::Ui, e: &mut FormElement) {
        let Form::Text { text, hoehe, .. } = &mut e.form else {
            return;
        };
        let feld = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
        if std::mem::take(&mut self.fb.text_fokus) {
            feld.request_focus();
        }
        ui.menu_button("Variable einfügen ⏷", |ui| {
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    let eigene = self
                        .projekt
                        .variablen
                        .keys()
                        .map(|k| (k.as_str(), "eigene"));
                    for (n, info) in FESTE_VARIABLEN.into_iter().chain(eigene) {
                        if ui.button(format!("{{{n}}}")).on_hover_text(info).clicked() {
                            // Der Platzhalter vom neuen Text wird ersetzt
                            if text == "Text" {
                                text.clear();
                            }
                            text.push_str(&format!("{{{n}}}"));
                            ui.close();
                        }
                    }
                });
        });
        egui::Grid::new("fb_text").num_columns(2).show(ui, |ui| {
            ui.label("Texthöhe");
            mm_feld(ui, hoehe, 0.5..=50.0);
            ui.end_row();
            ui.label("Ausrichtung");
            ui.horizontal(|ui| {
                for (a, name) in [
                    (Ausrichtung::Links, "links"),
                    (Ausrichtung::Mitte, "Mitte"),
                    (Ausrichtung::Rechts, "rechts"),
                ] {
                    ui.selectable_value(&mut e.ausrichtung, a, name);
                }
            });
            ui.end_row();
        });
    }

    /// Geändertes Teil ins Projekt schreiben (ein Rückgängig-Schritt pro Feld).
    /// Bei mehreren Teilen gelten nur Strich, Farbe und Füllung für alle.
    fn fb_uebernehmen(&mut self, ctx: &egui::Context, alt: &FormElement, neu: FormElement) {
        let feld = Self::aktives_feld(ctx);
        if *alt == neu {
            if feld != self.einstellung_feld {
                self.einstellung_feld = None;
            }
            return;
        }
        let blatt = self.blatt;
        let eigenes = self.projekt.blatt(blatt).and_then(|b| b.formblatt.clone());
        let vorher = (self.projekt.formblatt.clone(), eigenes);
        let auswahl = self.fb.auswahl.clone();
        let Ok(f) = self.projekt.formblatt_mut(blatt) else {
            return;
        };
        if let [i] = auswahl[..] {
            if let Some(e) = f.elemente.get_mut(i) {
                *e = neu;
            }
        } else {
            for i in auswahl {
                let Some(e) = f.elemente.get_mut(i) else {
                    continue;
                };
                if neu.breite != alt.breite {
                    e.breite = neu.breite;
                }
                if neu.farbe != alt.farbe {
                    e.farbe = neu.farbe;
                }
            }
        }
        self.einstellung_geaendert(feld, |p| {
            p.formblatt = vorher.0;
            if let Some(b) = p.blaetter.iter_mut().find(|b| b.id == blatt) {
                b.formblatt = vorher.1;
            }
        });
    }
}

fn name(e: &FormElement) -> &'static str {
    match &e.form {
        _ if e.bild.is_some() => "Bild",
        Form::Linie { .. } => "Linie",
        Form::Rechteck { .. } => "Rechteck",
        Form::Kreis { .. } => "Kreis",
        Form::Text { .. } => "Text",
        Form::Bogen { .. } => "Bogen",
        Form::Flaeche { .. } => "Fläche",
        Form::Scheibe { .. } => "Scheibe",
    }
}

/// Eingabefeld für eine Länge in mm.
fn mm_feld(ui: &mut egui::Ui, wert: &mut Laenge, bereich: std::ops::RangeInclusive<f64>) {
    let mut mm = wert.als_mm();
    let feld = egui::DragValue::new(&mut mm)
        .range(bereich)
        .speed(0.1)
        .max_decimals(2)
        .suffix(" mm");
    if ui.add(feld).changed() {
        *wert = Laenge::mm_f(mm);
    }
}

/// Position und Größe.
fn lage_felder(ui: &mut egui::Ui, form: &mut Form) {
    const ORT: std::ops::RangeInclusive<f64> = -500.0..=2000.0;
    const GROESSE: std::ops::RangeInclusive<f64> = 0.1..=2000.0;
    egui::Grid::new("fb_lage")
        .num_columns(4)
        .show(ui, |ui| match form {
            Form::Rechteck { a, b } => {
                let mut groesse = *b - *a;
                ui.label("X");
                mm_feld(ui, &mut a.x, ORT);
                ui.label("Y");
                mm_feld(ui, &mut a.y, ORT);
                ui.end_row();
                ui.label("Breite");
                mm_feld(ui, &mut groesse.x, GROESSE);
                ui.label("Höhe");
                mm_feld(ui, &mut groesse.y, GROESSE);
                ui.end_row();
                *b = *a + groesse;
            }
            Form::Text { position: p, .. } => {
                ui.label("X");
                mm_feld(ui, &mut p.x, ORT);
                ui.label("Y");
                mm_feld(ui, &mut p.y, ORT);
                ui.end_row();
            }
            Form::Kreis { mitte: p, radius } | Form::Scheibe { mitte: p, radius } => {
                ui.label("X");
                mm_feld(ui, &mut p.x, ORT);
                ui.label("Y");
                mm_feld(ui, &mut p.y, ORT);
                ui.end_row();
                ui.label("Radius");
                mm_feld(ui, radius, GROESSE);
                ui.end_row();
            }
            Form::Linie { .. } | Form::Bogen { .. } | Form::Flaeche { .. } => {}
        });
}

/// Farbe, Strichbreite, Füllung. Ein Bild hat nichts davon.
fn strich_felder(ui: &mut egui::Ui, e: &mut FormElement, mehrere: bool) {
    if e.bild.is_some() && !mehrere {
        return;
    }
    let farbfeld = |ui: &mut egui::Ui, f: &mut (u8, u8, u8)| {
        let mut rgb = [f.0, f.1, f.2];
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            *f = (rgb[0], rgb[1], rgb[2]);
        }
    };
    egui::Grid::new("fb_strich").num_columns(2).show(ui, |ui| {
        ui.label("Farbe");
        farbfeld(ui, &mut e.farbe);
        ui.end_row();
        if mehrere || !matches!(e.form, Form::Text { .. } | Form::Scheibe { .. }) {
            ui.label("Strichbreite");
            mm_feld(ui, &mut e.breite, 0.05..=10.0);
            ui.end_row();
        }
        if !mehrere && matches!(e.form, Form::Rechteck { .. } | Form::Kreis { .. }) {
            ui.label("Füllung");
            ui.horizontal(|ui| {
                let mut an = e.fuellung.is_some();
                if ui.checkbox(&mut an, "").changed() {
                    e.fuellung = an.then_some((230, 230, 230));
                }
                if let Some(f) = &mut e.fuellung {
                    farbfeld(ui, f);
                }
            });
            ui.end_row();
        }
    });
}
