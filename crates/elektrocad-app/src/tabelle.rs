//! Lange Tabellen schnell zeigen: nur die sichtbaren Zeilen werden gezeichnet.
//! Sieht aus wie `egui::Grid` mit Streifen. Jede Zeile ist gleich hoch.

use eframe::egui;
use egui::{Rect, TextWrapMode, Ui, UiBuilder, Vec2};

/// Gemerkte Spaltenbreiten einer Tabelle.
#[derive(Default)]
pub(crate) struct Tabelle {
    breiten: Vec<f32>,
    /// Zahl der Zeilen, für die `breiten` gemessen ist
    zeilen: Option<usize>,
}

impl Tabelle {
    /// Tabelle mit Kopfzeile und `anzahl` Zeilen. `zelle(ui, zeile, spalte)` zeichnet
    /// eine Zelle. Gibt zurück, wie viele Zeilen gezeichnet wurden.
    ///
    /// Beim ersten Mal (oder bei anderer Zeilenzahl) werden alle Zeilen gezeichnet,
    /// damit die Spaltenbreiten beim Rollen nicht springen.
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        kopf: &[&str],
        anzahl: usize,
        mut zelle: impl FnMut(&mut Ui, usize, usize),
    ) -> usize {
        let abstand = ui.spacing().item_spacing;
        let hoehe = ui.spacing().interact_size.y;
        let schritt = hoehe + abstand.y;
        if self.breiten.len() != kopf.len() {
            self.breiten = vec![0.0; kopf.len()];
        }
        let messen = self.zeilen != Some(anzahl);
        if messen {
            self.zeilen = Some(anzahl);
            // Mindestbreite wie bei `egui::Grid`
            self.breiten.fill(ui.spacing().interact_size.x);
            // Breiten stehen erst am Ende fest: gleich noch ein Bild
            ui.ctx().request_repaint();
        }
        let start = ui.cursor().min;
        let sicht = ui.clip_rect();
        let nr = |y: f32| ((y - start.y) / schritt).floor().max(0.0) as usize;
        // Zeile 0 = Kopf, danach die Zeilen der Tabelle
        let gesamt = anzahl + 1;
        let (von, bis) = if messen {
            (0, gesamt)
        } else {
            let bis = (nr(sicht.max.y) + 1).min(gesamt);
            (nr(sicht.min.y).min(bis), bis)
        };
        let alt = self.breiten.clone();
        let breite = |b: &[f32]| b.iter().sum::<f32>() + abstand.x * (b.len() - 1) as f32;
        for z in von..bis {
            let oben = start + Vec2::new(0.0, z as f32 * schritt);
            if z % 2 == 1 {
                let r = Rect::from_min_size(oben, Vec2::new(breite(&alt), hoehe));
                let r = r.expand2(0.5 * abstand.y * Vec2::Y).expand2(2.0 * Vec2::X);
                let farbe = ui.visuals().faint_bg_color;
                ui.painter().rect_filled(r, 2.0, farbe);
            }
            let mut x = 0.0;
            for (s, titel) in kopf.iter().enumerate() {
                let platz = Vec2::new(alt[s].max(1.0), hoehe);
                let feld = Rect::from_min_size(oben + Vec2::new(x, 0.0), platz);
                let bau = UiBuilder::new()
                    .id_salt((z, s))
                    .max_rect(feld)
                    .layout(egui::Layout::left_to_right(egui::Align::Center));
                let mut innen = ui.new_child(bau);
                innen.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                if z == 0 {
                    innen.strong(*titel);
                } else {
                    zelle(&mut innen, z - 1, s);
                }
                let b = &mut self.breiten[s];
                *b = b.max(innen.min_rect().width());
                x += alt[s] + abstand.x;
            }
        }
        let groesse = Vec2::new(breite(&self.breiten), gesamt as f32 * schritt - abstand.y);
        ui.allocate_space(groesse);
        bis - von
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_sichtbare_zeilen_aber_volle_groesse() {
        let ctx = egui::Context::default();
        let mut t = Tabelle::default();
        let text = |z: usize, s: usize| "x".repeat(if z == 700 { 40 } else { s + 1 });
        let mut bild = |rollen: f32, n: usize| {
            let mut aus = (0, Vec2::ZERO);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = egui::ScrollArea::both()
                        .max_height(200.0)
                        .vertical_scroll_offset(rollen)
                        .show(ui, |ui| {
                            t.zeigen(ui, &["A", "B"], n, |ui, z, s| {
                                ui.label(text(z, s));
                            })
                        });
                    aus = (r.inner, r.content_size);
                });
            });
            aus
        };
        // Erstes Bild misst alles, danach nur noch der sichtbare Teil
        let (n, groesse) = bild(0.0, 1000);
        assert_eq!(n, 1001);
        for rollen in [0.0, 5000.0, 20000.0] {
            let (n, g) = bild(rollen, 1000);
            assert!((5..20).contains(&n), "{n} bei {rollen}");
            // Breite der längsten Zeile bleibt, auch wenn sie nicht zu sehen ist
            assert_eq!(g, groesse);
        }
        assert!(bild(0.0, 2).0 == 3 && bild(0.0, 0).0 == 1);
    }

    #[test]
    fn so_gross_wie_das_raster_von_egui() {
        let ctx = egui::Context::default();
        let mut t = Tabelle::default();
        let (mut a, mut b) = (Vec2::ZERO, Vec2::ZERO);
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = egui::Grid::new("g").striped(true).show(ui, |ui| {
                        ui.strong("Kopf");
                        ui.strong("Zwei");
                        ui.end_row();
                        for i in 0..5 {
                            ui.monospace("mm".repeat(i));
                            ui.label("text");
                            ui.end_row();
                        }
                    });
                    a = r.response.rect.size();
                    let vorher = ui.cursor().min.y;
                    t.zeigen(ui, &["Kopf", "Zwei"], 5, |ui, z, s| {
                        if s == 0 {
                            ui.monospace("mm".repeat(z));
                        } else {
                            ui.label("text");
                        }
                    });
                    b = Vec2::new(
                        t.breiten[0] + 8.0 + t.breiten[1],
                        ui.cursor().min.y - vorher,
                    );
                });
            });
        }
        assert!((a.x - b.x).abs() < 1.0, "{a} {b}");
        assert!((a.y + 3.0 - b.y).abs() < 4.0, "{a} {b}");
    }
}
