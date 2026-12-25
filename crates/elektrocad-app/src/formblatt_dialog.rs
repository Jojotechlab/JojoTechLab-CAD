//! Dialog "Formblatt automatisch erzeugen": Papier, Maße, Spalten, Zeilen.

use ecad_core::formblatt::{Beschriftung, erzeugen, format_mit_rahmen};
use ecad_core::{Blattformat, Papier};

use super::*;

/// Eingaben im Dialog "Automatisch erzeugen". Maße in mm.
#[derive(Clone)]
pub(crate) struct ErzeugenDialog {
    /// Papier, auf das der Rahmen kommt
    basis: Blattformat,
    pub breite: f64,
    hoehe: f64,
    abstand_x: f64,
    abstand_y: f64,
    spalten: u32,
    zeilen: u32,
    pub spalte_start: u32,
    zeile_start: u32,
    pub beschriftung: Beschriftung,
    pub alle: bool,
}

impl ElektroCadApp {
    /// Dialog mit den Werten des Blatts öffnen.
    pub(crate) fn fb_dialog_oeffnen(&mut self) {
        let f = self.projekt.format_von(self.blatt);
        let r = f.rahmen();
        self.fb.dialog = Some(ErzeugenDialog {
            basis: f,
            breite: (r.max.x - r.min.x).als_mm(),
            hoehe: (r.max.y - r.min.y).als_mm(),
            abstand_x: r.min.x.als_mm(),
            abstand_y: r.min.y.als_mm(),
            spalten: f.spalten,
            zeilen: f.zeilen,
            spalte_start: f.spalte_start,
            zeile_start: f.zeile_start,
            beschriftung: Beschriftung::default(),
            alle: !self.projekt.hat_eigene_vorlage(self.blatt),
        });
    }

    /// Fenster "Formblatt automatisch erzeugen".
    pub(crate) fn fb_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.fb.dialog.take() else {
            return;
        };
        let (mut offen, mut los) = (true, false);
        let ergebnis = d.format();
        egui::Window::new("Formblatt automatisch erzeugen")
            .collapsible(false)
            .resizable(false)
            .default_pos([320.0, 90.0])
            .open(&mut offen)
            .show(ctx, |ui| {
                d.felder(ui);
                ui.checkbox(&mut self.gitter_zeigen, "Gitter zeigen (nur am Bildschirm)");
                ui.horizontal(|ui| {
                    ui.label("Gilt für");
                    ui.selectable_value(&mut d.alle, true, "alle Blätter");
                    ui.selectable_value(&mut d.alle, false, "nur dieses Blatt");
                });
                ui.separator();
                match &ergebnis {
                    Ok(f) => ui.weak(
                        format!(
                            "Spalte {} mm · Zeile {} mm",
                            f.spalten_breite.als_mm(),
                            f.zeilen_hoehe.als_mm()
                        )
                        .replace('.', ","),
                    ),
                    Err(e) => ui.colored_label(ui.visuals().warn_fg_color, e.to_string()),
                };
                ui.weak("Ersetzt das bisherige Formblatt. Strg+Z holt es zurück.");
                let knopf = egui::Button::new("Erzeugen");
                los = ui.add_enabled(ergebnis.is_ok(), knopf).clicked();
            });
        if los && let Ok(format) = ergebnis {
            self.formblatt_erzeugen(format, d.beschriftung, d.alle);
        } else if offen {
            self.fb.dialog = Some(d);
        }
    }

    pub(crate) fn formblatt_erzeugen(&mut self, format: Blattformat, b: Beschriftung, alle: bool) {
        let vorher = self.projekt.clone();
        let _ = self.projekt.vorlage_setzen(self.blatt, format, alle);
        let f = erzeugen(&format, b);
        let _ = self.projekt.formblatt_setzen(self.blatt, Some(f), alle);
        self.eingepasst = false;
        self.formblatt_getauscht(&vorher);
    }
}

impl ErzeugenDialog {
    /// Blattformat aus den Eingaben.
    pub fn format(&self) -> Result<Blattformat, ecad_core::rahmen::VorlageFehler> {
        let basis = Blattformat {
            spalten: self.spalten,
            zeilen: self.zeilen,
            spalte_start: self.spalte_start,
            zeile_start: self.zeile_start,
            ..self.basis
        };
        let ecke = (self.abstand_x, self.abstand_y);
        format_mit_rahmen(&basis, ecke, (self.breite, self.hoehe), self.beschriftung)
    }

    /// Anderes Papier: Maße vom Rahmen auf dessen Standard setzen.
    pub fn papier_waehlen(&mut self, papier: Papier, quer: bool) {
        let neu = Blattformat::neu(papier, quer, self.spalten, self.zeilen)
            // Zu viele Spalten für das Papier: weniger nehmen
            .or_else(|_| Blattformat::neu(papier, quer, 6, 6));
        if let Ok(f) = neu {
            let r = f.rahmen();
            self.breite = (r.max.x - r.min.x).als_mm();
            self.hoehe = (r.max.y - r.min.y).als_mm();
            self.abstand_x = r.min.x.als_mm();
            self.abstand_y = r.min.y.als_mm();
            self.spalten = f.spalten;
            self.zeilen = f.zeilen;
            self.basis = f;
        }
    }

    fn felder(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (mut papier, mut quer) = (self.basis.papier, self.basis.quer);
            ui.label("Papier");
            egui::ComboBox::from_id_salt("fb_papier")
                .width(60.0)
                .selected_text(papier.name())
                .show_ui(ui, |ui| {
                    for p in Papier::ALLE {
                        ui.selectable_value(&mut papier, p, p.name());
                    }
                });
            ui.selectable_value(&mut quer, true, "quer");
            ui.selectable_value(&mut quer, false, "hoch");
            if (papier, quer) != (self.basis.papier, self.basis.quer) {
                self.papier_waehlen(papier, quer);
            }
        });
        egui::Grid::new("fb_erzeugen")
            .num_columns(4)
            .show(ui, |ui| {
                let mm = |ui: &mut egui::Ui, name: &str, wert: &mut f64| {
                    ui.label(name);
                    ui.add(
                        egui::DragValue::new(wert)
                            .range(0.0..=1200.0)
                            .speed(0.5)
                            .max_decimals(1)
                            .suffix(" mm"),
                    );
                };
                mm(ui, "Breite", &mut self.breite);
                mm(ui, "Höhe", &mut self.hoehe);
                ui.end_row();
                mm(ui, "Abstand links", &mut self.abstand_x);
                mm(ui, "Abstand oben", &mut self.abstand_y);
                ui.end_row();
                ui.label("Spalten");
                let max = ecad_core::rahmen::MAX_SPALTEN;
                ui.add(egui::DragValue::new(&mut self.spalten).range(1..=max));
                ui.label("Zeilen");
                ui.add(egui::DragValue::new(&mut self.zeilen).range(1..=26));
                ui.end_row();
                ui.label("Erste Spalte");
                ui.add(egui::DragValue::new(&mut self.spalte_start).range(0..=999));
                ui.label("Erste Zeile");
                // Höchstens bis Z
                let letzte = 26 - self.zeilen.clamp(1, 26);
                self.zeile_start = self.zeile_start.min(letzte);
                egui::ComboBox::from_id_salt("fb_zeile_start")
                    .width(50.0)
                    .selected_text(Blattformat::zeilen_buchstabe(self.zeile_start).to_string())
                    .show_ui(ui, |ui| {
                        for i in 0..=letzte {
                            let name = Blattformat::zeilen_buchstabe(i).to_string();
                            ui.selectable_value(&mut self.zeile_start, i, name);
                        }
                    });
                ui.end_row();
            });
        ui.horizontal(|ui| {
            ui.label("Beschriftung");
            ui.checkbox(&mut self.beschriftung.oben, "oben");
            ui.checkbox(&mut self.beschriftung.unten, "unten");
            ui.checkbox(&mut self.beschriftung.links, "links");
            ui.checkbox(&mut self.beschriftung.rechts, "rechts");
        });
        ui.checkbox(
            &mut self.beschriftung.schriftfeld,
            "Schriftfeld unten rechts",
        );
    }
}
