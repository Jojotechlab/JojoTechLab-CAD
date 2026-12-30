//! Stromkreise und Querverweise (ausgelagert aus main.rs, unverändert).

use super::*;

impl ElektroCadApp {
    /// Kurze Stromkreis-Liste im Eigenschaften-Panel.
    pub(crate) fn stromkreise_kurz(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Stromkreise");
            if ui.button("Bearbeiten …").clicked() {
                self.kreise_offen = true;
            }
        });
        let (zeilen, ohne) = modul_haus::verteiler::verteilerplan(&self.projekt);
        egui::Grid::new("kreise_kurz")
            .num_columns(3)
            .show(ui, |ui| {
                for z in &zeilen {
                    ui.colored_label(Color32::from_rgb(90, 150, 255), &z.kreis.name);
                    ui.label(format!("{} {}", z.kreis.schutz, z.kreis.bezeichnung));
                    ui.weak(z.bauteile.join(", "));
                    ui.end_row();
                }
            });
        if zeilen.is_empty() {
            ui.weak("Noch keine Stromkreise.");
        }
        if !ohne.is_empty() {
            ui.colored_label(
                Color32::from_rgb(230, 160, 40),
                format!("Ohne Stromkreis: {}", ohne.join(", ")),
            );
        }
        ui.separator();
    }

    /// Fenster "Stromkreise / Verteiler".
    pub(crate) fn stromkreise_fenster(&mut self, ctx: &egui::Context) {
        let mut offen = self.kreise_offen;
        egui::Window::new("Stromkreise / Verteiler")
            .open(&mut offen)
            .default_width(820.0)
            .show(ctx, |ui| self.stromkreise_bearbeiten(ui));
        self.kreise_offen = offen;
    }

    /// Stromkreis-Liste (Verteilerplan) bearbeiten.
    pub(crate) fn stromkreise_bearbeiten(&mut self, ui: &mut egui::Ui) {
        let (zeilen, ohne) = modul_haus::verteiler::verteilerplan(&self.projekt);
        let mut aenderung: Option<(String, ecad_core::Stromkreis)> = None;
        let mut loeschen: Option<String> = None;
        let mut fokus = false;
        egui::Grid::new("stromkreise")
            .num_columns(8)
            .striped(true)
            .show(ui, |ui| {
                for t in [
                    "Kreis",
                    "Bezeichnung",
                    "Schutz",
                    "RCD",
                    "Leitung",
                    "Raum",
                    "Teile",
                    "",
                ] {
                    ui.weak(t);
                }
                ui.end_row();
                for z in &zeilen {
                    let alt = z.kreis.name.clone();
                    let mut k = z.kreis.clone();
                    let mut feld = |ui: &mut egui::Ui, text: &mut String, breite: f32| {
                        let a = ui.add_sized([breite, 20.0], egui::TextEdit::singleline(text));
                        fokus |= a.gained_focus();
                        a.changed()
                    };
                    let mut geaendert = feld(ui, &mut k.name, 40.0);
                    geaendert |= feld(ui, &mut k.bezeichnung, 150.0);
                    geaendert |= feld(ui, &mut k.schutz, 50.0);
                    geaendert |= feld(ui, &mut k.rcd, 80.0);
                    geaendert |= feld(ui, &mut k.leitung, 100.0);
                    geaendert |= feld(ui, &mut k.raum, 90.0);
                    ui.label(format!(
                        "{} Sd, {} Lt, {} Sch{}",
                        z.steckdosen,
                        z.leuchten,
                        z.schalter,
                        if z.geraete.is_empty() {
                            String::new()
                        } else {
                            format!(", {} Ger.", z.geraete.len())
                        }
                    ))
                    .on_hover_text(z.bauteile.join(", "));
                    if ui
                        .small_button("x")
                        .on_hover_text("Stromkreis löschen")
                        .clicked()
                    {
                        loeschen = Some(alt.clone());
                    }
                    ui.end_row();
                    if geaendert {
                        aenderung = Some((alt, k));
                    }
                }
            });
        if fokus {
            // Ein Rückgängig-Schritt pro Feld, nicht pro Taste
            self.verlauf.merken(&self.projekt);
        }
        if let Some((alt, neu)) = aenderung
            && self.projekt.stromkreis_aendern(&alt, neu).is_ok()
        {
            self.geaendert = true;
        }
        if let Some(name) = loeschen {
            let vorher = self.projekt.clone();
            if self.projekt.stromkreis_loeschen(&name).is_ok() {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
            }
        }
        if ui.button("+ Stromkreis").clicked() {
            let vorher = self.projekt.clone();
            let name = self.projekt.naechster_stromkreis();
            if self
                .projekt
                .stromkreis_anlegen(ecad_core::Stromkreis::neu(name, ""))
                .is_ok()
            {
                self.verlauf.merken(&vorher);
                self.geaendert = true;
            }
        }
        if !ohne.is_empty() {
            ui.colored_label(
                Color32::from_rgb(230, 160, 40),
                format!(
                    "Ohne Stromkreis: {} (Bauteil anklicken -> Stromkreis wählen)",
                    ohne.join(", ")
                ),
            );
        }
        self.protokoll_zeigen(ui);
        ui.weak("⚠ Nur ein Hilfsmittel: Schutz, Querschnitt und RCD prüft eine Elektrofachkraft.");
    }

    /// Querverweise der Kontakte auf diesem Blatt (von Hand überschreibbar).
    pub(crate) fn querverweise_bearbeiten(&mut self, ui: &mut egui::Ui) {
        if self.querverweise.is_empty() {
            return;
        }
        ui.separator();
        ui.heading("Querverweise");
        let autos = &self.querverweise_auto;
        let Some(b) = self
            .projekt
            .blaetter
            .iter_mut()
            .find(|b| b.id == self.blatt)
        else {
            return;
        };
        egui::Grid::new("querverweise")
            .num_columns(2)
            .show(ui, |ui| {
                for teil in b.bauteile.iter_mut().filter(|t| autos.contains_key(&t.id)) {
                    ui.label(&teil.kennzeichen);
                    let mut text = teil.verweis.clone().unwrap_or_default();
                    let feld = egui::TextEdit::singleline(&mut text)
                        .hint_text(autos[&teil.id].clone())
                        .desired_width(70.0);
                    if ui
                        .add(feld)
                        .on_hover_text("Kontakt: wo ist die Spule? Unterbrechung: wo geht es weiter? Leer = automatisch, \"-\" = ausblenden.")
                        .changed()
                    {
                        teil.verweis = (!text.trim().is_empty()).then_some(text);
                        self.geaendert = true;
                    }
                    ui.end_row();
                }
            });
        ui.weak("Kontaktspiegel steht unter der Spule (S = Schließer, Ö = Öffner, W = Wechsler).");
    }
}
