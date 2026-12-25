//! Kupferflächen im Fenster Platine: zeichnen und verwalten.
//!
//! Neue Fläche: Netz wählen, aktive Lage, Knopf „Fläche über ganze Platine“.
//! Fremde Netze werden mit Abstand ausgespart (wie im Gerber).

use eframe::egui;
use egui::{Color32, Pos2, Rect, Stroke};

use ecad_core::{Kupferflaeche, Kupferlage, Platine, Punkt};
use modul_platine::flaechen::{Aussparung, RechteckMm};

use crate::platine_kupfer_bild::lagen_farbe;

/// Alle Flächen malen: erst andere Lagen (blass), dann die aktive.
/// `formen` = Rechteck und Aussparungen zu jeder Fläche,
/// `grund` = Farbe der Platte (für die Aussparungen).
pub fn flaechen_malen(
    maler: &egui::Painter,
    platine: &Platine,
    formen: &[(RechteckMm, Vec<Aussparung>)],
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
    aktiv: Kupferlage,
    grund: Color32,
) {
    let bild = |(x, y): (f64, f64)| zu_bild(Punkt::mm_f(x, y));
    for erst_andere in [true, false] {
        let flaechen = platine.flaechen.iter().zip(formen);
        for (f, (r, aus)) in flaechen.filter(|(f, _)| (f.lage != aktiv) == erst_andere) {
            let staerke = if erst_andere { 0.18 } else { 0.4 };
            let farbe = lagen_farbe(f.lage).gamma_multiply(staerke);
            maler.rect_filled(Rect::from_two_pos(bild(r.0), bild(r.1)), 0.0, farbe);
            for a in aus {
                match a {
                    Aussparung::Rechteck(p, q) => {
                        maler.rect_filled(Rect::from_two_pos(bild(*p), bild(*q)), 0.0, grund);
                    }
                    Aussparung::Kreis(m, rad) => {
                        maler.circle_filled(bild(*m), *rad as f32 * massstab, grund);
                    }
                    Aussparung::Zug(punkte, b) => {
                        let w = *b as f32 * massstab;
                        for s in punkte.windows(2) {
                            maler.line_segment([bild(s[0]), bild(s[1])], Stroke::new(w, grund));
                            maler.circle_filled(bild(s[0]), w / 2.0, grund);
                        }
                        if let Some(l) = punkte.last() {
                            maler.circle_filled(bild(*l), w / 2.0, grund);
                        }
                    }
                }
            }
        }
    }
}

impl super::ElektroCadApp {
    /// Abschnitt „Kupferflächen“ in der rechten Spalte.
    pub(crate) fn platine_flaechen_bericht(&mut self, ui: &mut egui::Ui) {
        let Some(p) = &self.projekt.platine else {
            return;
        };
        let lage = self.platinen.flaeche.routen.lage;
        self.platinen.rechnung.aktualisieren(p);
        let netze = &self.platinen.rechnung.netze;
        let mut loeschen: Option<usize> = None;
        let mut neu = false;
        ui.separator();
        ui.strong("Kupferflächen");
        for (i, f) in p.flaechen.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.colored_label(lagen_farbe(f.lage), "■");
                ui.label(format!("{} ({})", f.netz, f.lage.name()));
                if ui
                    .small_button("x")
                    .on_hover_text("Fläche löschen")
                    .clicked()
                {
                    loeschen = Some(i);
                }
            });
        }
        let wahl = &mut self.platinen.flaechen_netz;
        if wahl.as_ref().is_none_or(|n| !netze.contains_key(n)) {
            // Vorschlag: Netz mit den meisten Anschlüssen (oft Masse)
            *wahl = netze
                .iter()
                .max_by_key(|(_, a)| a.len())
                .map(|(n, _)| n.clone());
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("flaeche_netz")
                .selected_text(wahl.clone().unwrap_or_else(|| "–".into()))
                .show_ui(ui, |ui| {
                    for n in netze.keys() {
                        ui.selectable_value(wahl, Some(n.clone()), n);
                    }
                });
            neu = ui
                .button(format!("Fläche über ganze Platine ({})", lage.name()))
                .on_hover_text("Aktive Lage, z. B. Masse unten")
                .clicked();
        });
        ui.weak("Fläche verbindet nur, wenn sie zusammenhängt: im Gerber-Betrachter prüfen.");
        let netz = wahl.clone();
        if let Some(i) = loeschen {
            self.verlauf.merken(&self.projekt);
            if let Some(p) = self.projekt.platine.as_mut() {
                p.flaechen.remove(i);
            }
            self.geaendert = true;
        }
        if let (true, Some(netz)) = (neu, netz) {
            self.verlauf.merken(&self.projekt);
            if let Some(p) = self.projekt.platine.as_mut() {
                let ecken = p.umriss;
                p.flaechen.push(Kupferflaeche { netz, lage, ecken });
            }
            self.geaendert = true;
        }
    }
}
