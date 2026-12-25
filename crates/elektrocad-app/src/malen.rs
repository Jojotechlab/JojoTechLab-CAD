//! Malen von Text, Formen und Rahmen (ausgelagert aus main.rs, unverändert).

use super::*;

/// Ausrichtung aus dem Blattbild für egui.
pub(crate) fn ausrichtung(
    w: ecad_core::blattbild::Waagerecht,
    s: ecad_core::blattbild::Senkrecht,
) -> Align2 {
    use ecad_core::blattbild::{Senkrecht as S, Waagerecht as W};
    use egui::Align;
    Align2([
        match w {
            W::Links => Align::Min,
            W::Mitte => Align::Center,
            W::Rechts => Align::Max,
        },
        match s {
            S::Oben => Align::Min,
            S::Mitte => Align::Center,
            S::Unten => Align::Max,
        },
    ])
}

impl ElektroCadApp {
    /// Text in Welt-Größe (Höhe in mm). Zu kleine Schrift wird weggelassen.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn text(
        &self,
        maler: &egui::Painter,
        mitte: Pos2,
        p: Punkt,
        ausrichtung: Align2,
        text: &str,
        hoehe_mm: f64,
        farbe: Color32,
    ) {
        let groesse = self.ansicht.pixel(Laenge::mm_f(hoehe_mm)) * 1.25;
        if groesse < 4.0 || text.is_empty() {
            return;
        }
        let b = self.ansicht.zu_bild(p);
        maler.text(
            Pos2::new(mitte.x + b.x, mitte.y + b.y),
            ausrichtung,
            text,
            FontId::proportional(groesse.min(200.0)),
            farbe,
        );
    }

    /// Eine Grundform (schon auf das Blatt umgerechnet) zeichnen.
    pub(crate) fn form_zeichnen(
        &self,
        maler: &egui::Painter,
        mitte: Pos2,
        form: &Form,
        strich: Stroke,
        fuellung: Color32,
    ) {
        let a = &self.ansicht;
        let zu_bild = |p: Punkt| {
            let b = a.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        match form {
            Form::Linie { punkte } => {
                maler.add(egui::Shape::line(
                    punkte.iter().map(|p| zu_bild(*p)).collect(),
                    strich,
                ));
            }
            Form::Rechteck { a: p, b: q } => {
                let r = Rect::from_min_max(zu_bild(*p), zu_bild(*q));
                maler.rect_filled(r, 0.0, fuellung);
                maler.rect_stroke(r, 0.0, strich, StrokeKind::Middle);
            }
            Form::Kreis { mitte: c, radius } => {
                let r = a.pixel(*radius);
                maler.circle_filled(zu_bild(*c), r, fuellung);
                maler.circle_stroke(zu_bild(*c), r, strich);
            }
            Form::Text {
                position,
                text,
                hoehe,
            } => {
                self.text(
                    maler,
                    mitte,
                    *position,
                    Align2::CENTER_CENTER,
                    text,
                    hoehe.als_mm(),
                    strich.color,
                );
            }
            Form::Bogen { .. } => {
                maler.add(egui::Shape::line(
                    form.umriss().iter().map(|p| zu_bild(*p)).collect(),
                    strich,
                ));
            }
            Form::Flaeche { punkte } => {
                maler.add(egui::Shape::convex_polygon(
                    punkte.iter().map(|p| zu_bild(*p)).collect(),
                    strich.color,
                    strich,
                ));
            }
            Form::Scheibe { mitte: c, radius } => {
                maler.circle_filled(zu_bild(*c), a.pixel(*radius), strich.color);
            }
        }
    }

    /// Gitter: Spalten- und Zeilengrenzen über den Zeichenbereich (ein/aus).
    pub(crate) fn gitter_zeichnen(&self, maler: &egui::Painter, mitte: Pos2) {
        let format = self.projekt.format_von(self.blatt);
        let zu_bild = |p: Punkt| {
            let b = self.ansicht.zu_bild(p);
            Pos2::new(mitte.x + b.x, mitte.y + b.y)
        };
        if self.gitter_zeigen {
            let gitter = Stroke::new(0.6_f32, Color32::from_rgb(150, 170, 210));
            let z = format.zeichenbereich();
            for nr in 2..=format.spalten {
                if let Some(sp) = format.spalte(nr) {
                    maler.line_segment(
                        [
                            zu_bild(Punkt::neu(sp.min.x, z.min.y)),
                            zu_bild(Punkt::neu(sp.min.x, z.max.y)),
                        ],
                        gitter,
                    );
                }
            }
            for i in 1..format.zeilen {
                if let Some(ze) = format.zeile(i) {
                    maler.line_segment(
                        [
                            zu_bild(Punkt::neu(z.min.x, ze.min.y)),
                            zu_bild(Punkt::neu(z.max.x, ze.min.y)),
                        ],
                        gitter,
                    );
                }
            }
        }
    }
}

/// Strecken malen, vorher zusammengefasst: übereinanderliegende Linien
/// werden nur einmal gemalt (sonst wirken sie dick). Runde Enden schließen die Ecken.
pub(crate) fn strecken_malen(
    maler: &egui::Painter,
    strecken: &[(Punkt, Punkt)],
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    strich: Stroke,
) {
    for (a, b) in ecad_core::strecken::vereinigen(strecken) {
        let (a, b) = (zu_bild(a), zu_bild(b));
        maler.line_segment([a, b], strich);
        maler.circle_filled(a, strich.width / 2.0, strich.color);
        maler.circle_filled(b, strich.width / 2.0, strich.color);
    }
}
