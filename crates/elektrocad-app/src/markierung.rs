//! Markierung (orange), Vorschau beim Setzen/Zeichnen und Fadenkreuz.

use super::*;

impl ElektroCadApp {
    pub(crate) fn markierung_zeichnen(&self, maler: &egui::Painter, mitte: Pos2) {
        let zu_bild = |a: &Ansicht, p: Punkt| {
            let b = a.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        let Some(blatt) = self.projekt.blatt(self.blatt) else {
            return;
        };
        // Markierung (orange) und Vorschau
        let orange = Color32::from_rgb(230, 120, 20);
        let markiert = Stroke::new(2.5_f32, orange);
        match self.auswahl {
            Some(Treffer::Bauteil(id)) => {
                if let Some(t) = blatt.bauteile.iter().find(|t| t.id == id) {
                    let (a, b) = ecad_editor::auswahl::bauteil_grenzen(&self.projekt, t);
                    let r =
                        Rect::from_min_max(zu_bild(&self.ansicht, a), zu_bild(&self.ansicht, b));
                    maler.rect_stroke(r.expand(4.0), 2.0, markiert, StrokeKind::Outside);
                }
            }
            Some(Treffer::Leitung(id)) => {
                if let Some(l) = blatt.leitungen.iter().find(|l| l.id == id) {
                    let punkte = l
                        .punkte
                        .iter()
                        .map(|p| zu_bild(&self.ansicht, *p))
                        .collect();
                    maler.add(egui::Shape::line(punkte, markiert));
                }
            }
            Some(Treffer::Raum(id)) => {
                if let Some(r) = blatt.raeume.iter().find(|r| r.id == id) {
                    let rect = Rect::from_min_max(
                        zu_bild(&self.ansicht, r.min),
                        zu_bild(&self.ansicht, r.max),
                    );
                    maler.rect_stroke(rect, 0.0, markiert, StrokeKind::Outside);
                }
            }
            Some(Treffer::Text(id)) => {
                if let Some(t) = self.projekt.text(id) {
                    let (a, b) = t.grenzen();
                    let r =
                        Rect::from_min_max(zu_bild(&self.ansicht, a), zu_bild(&self.ansicht, b));
                    maler.rect_stroke(r.expand(3.0), 2.0, markiert, StrokeKind::Outside);
                }
            }
            None => {}
        }
        self.gruppe_zeichnen(maler, mitte);
        if let Some(p) = self.maus_welt {
            // Symbol-Werkzeug: Symbol grau an der Maus zeigen
            if self.werkzeug == "Symbol"
                && let Some(s) = self.projekt.symbole.get(&self.symbol_wahl)
            {
                let grau = Stroke::new(1.5_f32, Color32::from_gray(150));
                for form in &s.grafik {
                    let form = form.platzieren(&ecad_core::Lage::bei(p));
                    self.form_zeichnen(maler, mitte, &form, grau, Color32::TRANSPARENT);
                }
            }
            // Leitung-Werkzeug: gezeichnete Punkte + Gummiband zur Maus
            if let Some(&letzter) = self.leitung_punkte.last() {
                let mut punkte: Vec<Pos2> = self
                    .leitung_punkte
                    .iter()
                    .map(|q| zu_bild(&self.ansicht, *q))
                    .collect();
                for q in self.gummiband(letzter, p) {
                    punkte.push(zu_bild(&self.ansicht, q));
                }
                maler.add(egui::Shape::line(punkte, Stroke::new(2.0_f32, orange)));
            }
        }

        self.fang_zeichnen(maler, mitte);

        // Fadenkreuz am Fangpunkt
        if let Some(p) = self.maus_welt {
            let q = zu_bild(&self.ansicht, p);
            let s = Stroke::new(1.0_f32, Color32::from_rgb(220, 120, 30));
            maler.line_segment([q - Vec2::new(6.0, 0.0), q + Vec2::new(6.0, 0.0)], s);
            maler.line_segment([q - Vec2::new(0.0, 6.0), q + Vec2::new(0.0, 6.0)], s);
        }
    }
}
