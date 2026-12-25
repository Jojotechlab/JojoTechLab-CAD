//! Lineal am Rand der Zeichenfläche: Spalten, Zeilen und Schilder der
//! Potenzialschienen ("L1 -> 3.A1"), auch wenn ihr Ende nicht im Bild ist.

use super::*;

const BREITE: f32 = 20.0;

impl ElektroCadApp {
    /// Klick auf ein Schienen-Schild: zum Blatt springen. `true` = getroffen.
    pub(crate) fn skala_klick(&mut self, antwort: &egui::Response) -> bool {
        let Some(maus) = antwort.interact_pointer_pos() else {
            return false;
        };
        let ziel = self.mehr.skala_ziele.iter().find(|(r, _)| r.contains(maus));
        let Some(nr) = ziel.map(|(_, n)| *n) else {
            return false;
        };
        if antwort.clicked()
            && let Some(id) = self.projekt.blaetter.get(nr.wrapping_sub(1)).map(|b| b.id)
        {
            self.blatt_wechseln(id);
        }
        true
    }

    pub(crate) fn skala_zeichnen(&mut self, ui: &egui::Ui, maler: &egui::Painter, flaeche: Rect) {
        self.mehr.skala_ziele.clear();
        if !self.mehr.skala {
            return;
        }
        let mitte = flaeche.center();
        let format = self.projekt.format_von(self.blatt);
        let x_von = |x: Laenge| mitte.x + self.ansicht.zu_bild(Punkt::neu(x, Laenge(0))).x;
        let y_von = |y: Laenge| mitte.y + self.ansicht.zu_bild(Punkt::neu(Laenge(0), y)).y;
        let v = ui.visuals();
        let (grund, schrift) = (v.panel_fill, v.text_color());
        let linie = Stroke::new(1.0_f32, v.weak_text_color());
        let font = FontId::proportional(12.0);
        let oben = Rect::from_min_size(flaeche.min, Vec2::new(flaeche.width(), BREITE));
        let links = Rect::from_min_max(
            Pos2::new(flaeche.min.x, flaeche.min.y + BREITE),
            Pos2::new(flaeche.min.x + BREITE, flaeche.max.y),
        );
        maler.rect_filled(oben, 0.0, grund);
        maler.rect_filled(links, 0.0, grund);
        // Beschriftung bleibt im Bild, auch wenn das Feld nur zum Teil zu sehen ist
        let sichtbare_mitte = |a: f32, b: f32, lo: f32, hi: f32| {
            let (a, b) = (a.max(lo), b.min(hi));
            (b - a > 14.0).then_some((a + b) / 2.0)
        };
        for nr in 1..=format.spalten {
            let Some(r) = format.spalte(nr) else { continue };
            let (a, b) = (x_von(r.min.x), x_von(r.max.x));
            for x in [a, b].into_iter().filter(|x| *x > links.max.x) {
                maler.line_segment([Pos2::new(x, oben.min.y), Pos2::new(x, oben.max.y)], linie);
            }
            if let Some(x) = sichtbare_mitte(a, b, links.max.x, oben.max.x) {
                let p = Pos2::new(x, oben.center().y);
                maler.text(p, Align2::CENTER_CENTER, nr, font.clone(), schrift);
            }
        }
        for i in 0..format.zeilen {
            let Some(r) = format.zeile(i) else { continue };
            let (a, b) = (y_von(r.min.y), y_von(r.max.y));
            for y in [a, b].into_iter().filter(|y| *y > oben.max.y) {
                maler.line_segment(
                    [Pos2::new(links.min.x, y), Pos2::new(links.max.x, y)],
                    linie,
                );
            }
            if let Some(y) = sichtbare_mitte(a, b, oben.max.y, links.max.y) {
                let p = Pos2::new(links.center().x, y);
                let name = format.zeilen_name(i);
                maler.text(p, Align2::CENTER_CENTER, name, font.clone(), schrift);
            }
        }
        // Mausposition als kleine Marken
        if let Some(p) = self.maus_welt {
            let rot = Stroke::new(2.0_f32, Color32::from_rgb(220, 120, 30));
            let (x, y) = (x_von(p.x), y_von(p.y));
            maler.line_segment([Pos2::new(x, oben.min.y), Pos2::new(x, oben.max.y)], rot);
            maler.line_segment([Pos2::new(links.min.x, y), Pos2::new(links.max.x, y)], rot);
        }
        self.mehr.skala_ziele = self.schienen_schilder(maler, flaeche, &y_von, &x_von);
    }

    /// Schild je Schiene am linken und rechten Bildrand, wenn ihr Ende nicht zu sehen ist.
    fn schienen_schilder(
        &self,
        maler: &egui::Painter,
        flaeche: Rect,
        y_von: &dyn Fn(Laenge) -> f32,
        x_von: &dyn Fn(Laenge) -> f32,
    ) -> Vec<(Rect, usize)> {
        let mut ziele = Vec::new();
        let Some(blatt) = self.projekt.blatt(self.blatt) else {
            return ziele;
        };
        let (rand_l, rand_r) = (flaeche.min.x + BREITE, flaeche.max.x);
        for s in &blatt.schienen {
            let (a, b) = s.strecke();
            let (xa, xb, y) = (x_von(a.x), x_von(b.x), y_von(a.y));
            let im_bild = y > flaeche.min.y + BREITE && y < flaeche.max.y;
            if !im_bild || xb < rand_l || xa > rand_r {
                continue;
            }
            let v = self.verweise.iter().find(|v| v.schiene == s.id);
            let (woher, wohin) = v.map_or(("", ""), |v| (&v.links, &v.rechts));
            let name = &s.potenzial;
            let mut schild = |x: f32, seite: Align2, text: String, ziel: &str| {
                let font = FontId::proportional(13.0);
                let bild = maler.layout_no_wrap(text, font, Color32::WHITE);
                let r = seite.anchor_size(Pos2::new(x, y), bild.size() + Vec2::new(8.0, 2.0));
                maler.rect_filled(r, 3.0, Color32::from_gray(45));
                let rand = Stroke::new(2.0_f32, self.potenzial_farbe(name));
                maler.rect_stroke(r, 3.0, rand, StrokeKind::Outside);
                maler.galley(r.min + Vec2::new(4.0, 1.0), bild, Color32::WHITE);
                if let Some(n) = ziel.split('.').next().and_then(|n| n.parse().ok()) {
                    ziele.push((r, n));
                }
            };
            if xa < rand_l {
                let text = match woher {
                    "" => name.clone(),
                    w => format!("{w} -> {name}"),
                };
                schild(rand_l + 3.0, Align2::LEFT_CENTER, text, woher);
            }
            if xb > rand_r {
                let text = match wohin {
                    "" => name.clone(),
                    w => format!("{name} -> {w}"),
                };
                schild(rand_r - 4.0, Align2::RIGHT_CENTER, text, wohin);
            }
        }
        ziele
    }
}
