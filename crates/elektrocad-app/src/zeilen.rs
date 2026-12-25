//! Lange Listen schnell zeigen: nur sichtbare Zeilen werden gezeichnet.
//!
//! ```text
//!   Zeile 1  ┐ Lücke, so hoch wie die Zeilen beim letzten Mal
//!   Zeile 2  ┘
//!   ┌─────────┐
//!   │ Zeile 3 │ sichtbar: zeichnen
//!   └─────────┘
//!   Zeile 4    Lücke
//! ```
//!
//! Zu jeder Zeile gehört ein Fingerabdruck ihres Inhalts. Ändert er sich, wird
//! die Zeile neu gezeichnet und gemessen. So stimmt der Rollbalken immer.

use std::hash::{Hash, Hasher};

use eframe::egui;
use egui::{Response, Ui, Vec2};

use ecad_core::schnell::SchnellHash;

/// Fingerabdruck eines Inhalts.
pub(crate) fn finger(inhalt: impl Hash) -> u64 {
    let mut h = SchnellHash::default();
    inhalt.hash(&mut h);
    h.finish()
}

/// Gemerkte Größen der Zeilen einer Liste.
#[derive(Default)]
pub(crate) struct Zeilen {
    /// Breite und Auflösung: danach brechen lange Zeilen anders um
    platz: (f32, f32),
    groessen: Vec<(u64, Vec2)>,
}

impl Zeilen {
    /// `anzahl` Zeilen untereinander zeigen. `finger` = Fingerabdruck einer Zeile,
    /// `zeile` = eine Zeile zeichnen. Gibt zurück, wie viele gezeichnet wurden.
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        anzahl: usize,
        finger: impl Fn(usize) -> u64,
        mut zeile: impl FnMut(&mut Ui, usize) -> Response,
    ) -> usize {
        let platz = (ui.available_width(), ui.ctx().pixels_per_point());
        if self.platz != platz {
            self.platz = platz;
            self.groessen.clear();
        }
        self.groessen.truncate(anzahl);
        let sichtbar = ui.clip_rect().y_range();
        let abstand = ui.spacing().item_spacing.y;
        let mut gezeichnet = 0;
        // Übersprungene Zeilen: Anzahl und Größe der Lücke
        let mut luecke = (0, Vec2::ZERO);
        let mut y = ui.cursor().top();
        for i in 0..anzahl {
            let f = finger(i);
            if let Some((alt, g)) = self.groessen.get(i)
                && *alt == f
                && (y + g.y < sichtbar.min || y > sichtbar.max)
            {
                if luecke.0 > 0 {
                    luecke.1.y += abstand;
                }
                luecke = (
                    luecke.0 + 1,
                    Vec2::new(luecke.1.x.max(g.x), luecke.1.y + g.y),
                );
                y += g.y + abstand;
                continue;
            }
            luecke_lassen(ui, &mut luecke);
            let g = (f, zeile(ui, i).rect.size());
            match self.groessen.get_mut(i) {
                Some(alt) => *alt = g,
                None => self.groessen.push(g),
            }
            gezeichnet += 1;
            y = ui.cursor().top();
        }
        luecke_lassen(ui, &mut luecke);
        gezeichnet
    }
}

/// Platz für übersprungene Zeilen lassen. Die Nummern der Zeilen zählen weiter,
/// damit jede Zeile ihre Kennung behält (z. B. für markierten Text).
fn luecke_lassen(ui: &mut Ui, luecke: &mut (usize, Vec2)) {
    let (anzahl, groesse) = std::mem::take(luecke);
    if anzahl > 0 {
        ui.allocate_space(groesse);
        ui.skip_ahead_auto_ids(anzahl - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Bild mit Rollbereich: (gezeichnete Zeilen, Höhe des Inhalts, Lage der letzten).
    fn bild(ctx: &egui::Context, z: &mut Zeilen, texte: &[String], rollen: f32) -> (usize, f32) {
        let mut ergebnis = (0, 0.0);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let aus = egui::ScrollArea::vertical()
                    .max_height(100.0)
                    .vertical_scroll_offset(rollen)
                    .show(ui, |ui| {
                        z.zeigen(
                            ui,
                            texte.len(),
                            |i| finger(&texte[i]),
                            |ui, i| ui.label(&texte[i]),
                        )
                    });
                ergebnis = (aus.inner, aus.content_size.y);
            });
        });
        ergebnis
    }

    #[test]
    fn nur_sichtbare_zeilen_und_gleiche_hoehe() {
        let ctx = egui::Context::default();
        // Jede siebte Zeile ist so lang, dass sie umbricht
        let mut texte: Vec<String> = (0..500)
            .map(|i| format!("Zeile {i} ").repeat(if i % 7 == 0 { 400 } else { 1 }))
            .collect();
        let mut z = Zeilen::default();
        bild(&ctx, &mut z, &texte, 0.0);
        z = Zeilen::default();
        let (alle, hoehe) = bild(&ctx, &mut z, &texte, 0.0);
        assert_eq!(alle, 500);
        for rollen in [0.0, 1234.0, hoehe] {
            let (n, h) = bild(&ctx, &mut z, &texte, rollen);
            assert!((1..60).contains(&n), "{n} bei {rollen}");
            assert!((h - hoehe).abs() < 0.5, "{h} statt {hoehe}");
        }
        // Zeile außerhalb wird länger: neu messen, Höhe stimmt sofort
        texte[400] = "lang ".repeat(3000);
        let (_, h) = bild(&ctx, &mut z, &texte, 0.0);
        let frisch = bild(&ctx, &mut Zeilen::default(), &texte, 0.0).1;
        assert!(h > hoehe && (h - frisch).abs() < 0.5, "{h} statt {frisch}");
        // Weniger Zeilen
        texte.truncate(3);
        assert!(bild(&ctx, &mut z, &texte, 0.0).0 <= 3);
    }
}
