//! Bedienleiste und Bericht für Kupfer (Etappe P4):
//! Werkzeug-Knöpfe, aktive Lage, Kurzschlüsse, Bahnbreite und Spannung pro Netz.

use eframe::egui;

use ecad_core::{Kupferlage, Laenge};
use modul_platine::isolation::{spannung, spannung_setzen};
use modul_platine::routen::netzbreite_setzen;
use modul_platine::strom::{ERWAERMUNG_K, KUPFER_UM, strom_max};

use crate::platine_routen::PlatinenWerkzeug;

impl super::ElektroCadApp {
    /// Knöpfe Auswahl / Leiterbahn / Via und die aktive Kupferlage.
    pub(crate) fn platine_kupfer_werkzeuge(&mut self, ui: &mut egui::Ui) {
        let lagen = self.projekt.platine.as_ref().map_or(2, |p| p.lagen);
        let r = &mut self.platinen.flaeche.routen;
        // Lage gibt es nicht mehr (z. B. von 4 auf 2 Lagen gewechselt)
        if !Kupferlage::alle(lagen).contains(&r.lage) {
            r.lage = Kupferlage::Oben;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Werkzeug:");
            let alt = r.werkzeug;
            let knoepfe = [
                (
                    PlatinenWerkzeug::Auswahl,
                    "Auswahl",
                    "Teile, Bahnen und Vias markieren",
                ),
                (
                    PlatinenWerkzeug::Leiterbahn,
                    "Leiterbahn",
                    "Klick auf Pad startet, Klick setzt Knick, Doppelklick oder Ziel-Pad beendet",
                ),
                (
                    PlatinenWerkzeug::Via,
                    "Via",
                    "Klick auf eine Bahn oder ein Pad setzt ein Via",
                ),
            ];
            for (w, text, hilfe) in knoepfe {
                ui.selectable_value(&mut r.werkzeug, w, text)
                    .on_hover_text(hilfe);
            }
            if r.werkzeug != alt {
                r.laufend = None;
                r.meldung = None;
            }
            ui.separator();
            ui.label("Lage:");
            egui::ComboBox::from_id_salt("platine_kupferlage")
                .selected_text(r.lage.name())
                .show_ui(ui, |ui| {
                    for l in Kupferlage::alle(lagen) {
                        ui.selectable_value(&mut r.lage, l, l.name());
                    }
                });
            ui.weak("L = Lage wechseln, V = Via + Lage, Esc = Abbruch, Entf = löschen");
            if let Some(m) = &r.meldung {
                ui.colored_label(ui.visuals().warn_fg_color, m);
            }
        });
    }

    /// Rechte Spalte unten: Kurzschlüsse und Bahnbreite pro Netz.
    pub(crate) fn platine_kupfer_bericht(&mut self, ui: &mut egui::Ui) {
        let Some(p) = &self.projekt.platine else {
            return;
        };
        self.platinen.rechnung.aktualisieren(p);
        let r = &self.platinen.rechnung;
        ui.separator();
        ui.strong("Kupfer");
        ui.label(format!(
            "Leiterbahnen: {}, Vias: {}",
            p.bahnen.len(),
            p.vias.len()
        ));
        if r.kurzschluesse.is_empty() {
            ui.colored_label(egui::Color32::from_rgb(80, 180, 80), "✔ kein Kurzschluss");
        }
        for netze in &r.kurzschluesse {
            let t = format!("⚠ Kurzschluss: {}", netze.join(" + "));
            ui.colored_label(egui::Color32::from_rgb(230, 70, 60), t);
        }
        ui.separator();
        ui.strong("Netze: Breite und Spannung");
        ui.weak("Strom = Richtwert für Außenlage, 35 µm Kupfer, 10 K wärmer. Im Zweifel breiter.");
        ui.weak(
            "Spannung (V): z. B. 230 bei L und N. Der DRC prüft dann Luft- und Kriechstrecken.",
        );
        // Neue Breite / Spannung und ob ein Rückgängig-Schritt gemerkt wird
        let mut neu: Option<(String, f64, bool)> = None;
        let mut volt: Option<(String, u32, bool)> = None;
        egui::ScrollArea::vertical()
            .id_salt("platine_breiten")
            .max_height(220.0)
            .show(ui, |ui| {
                egui::Grid::new("platine_breiten_grid")
                    .striped(true)
                    .show(ui, |ui| {
                        for netz in r.netze.keys() {
                            let alt = p.regeln.breite_fuer(netz).als_mm();
                            let mut b = alt;
                            ui.monospace(netz);
                            let a = ui.add(
                                egui::DragValue::new(&mut b)
                                    .range(0.1..=10.0)
                                    .speed(0.05)
                                    .suffix(" mm"),
                            );
                            let i = strom_max(b, KUPFER_UM, ERWAERMUNG_K, true);
                            ui.weak(format!("ca. {i:.1} A"));
                            let u_alt = spannung(p, netz);
                            let mut u = u_alt;
                            let v = ui
                                .add(egui::DragValue::new(&mut u).range(0..=1000).suffix(" V"))
                                .on_hover_text("Höchste Spannung gegen andere Netze");
                            ui.end_row();
                            // Beim Ziehen nur einmal am Anfang merken
                            let merken = a.drag_started() || !a.dragged();
                            if (b - alt).abs() > 1e-9 {
                                neu = Some((netz.clone(), b, merken));
                            }
                            if u != u_alt {
                                volt = Some((netz.clone(), u, v.drag_started() || !v.dragged()));
                            }
                        }
                    });
            });
        if let Some((netz, b, merken)) = neu {
            if merken {
                self.verlauf.merken(&self.projekt);
            }
            if let Some(p) = self.projekt.platine.as_mut() {
                netzbreite_setzen(p, &netz, Laenge::mm_f(b));
            }
            self.geaendert = true;
        }
        if let Some((netz, u, merken)) = volt {
            if merken {
                self.verlauf.merken(&self.projekt);
            }
            if let Some(p) = self.projekt.platine.as_mut() {
                spannung_setzen(p, &netz, u);
            }
            self.geaendert = true;
        }
    }
}
