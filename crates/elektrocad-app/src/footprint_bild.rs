//! Footprint zeichnen: Pads, Bohrungen, Druck, Umriss, Courtyard.
//!
//! Farben angelehnt an Platinen-Programme (dunkler Grund):
//! Kupfer THT = gold, SMD = rot, Druck = hellgelb, Courtyard = violett.

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

use ecad_core::{Footprint, Form, Pad, PadForm, Punkt};

/// Was angezeigt wird.
#[derive(Clone, Copy)]
pub struct Ebenen {
    pub druck: bool,
    pub umriss: bool,
    pub courtyard: bool,
    pub nummern: bool,
}

impl Default for Ebenen {
    fn default() -> Ebenen {
        Ebenen {
            druck: true,
            umriss: true,
            courtyard: true,
            nummern: true,
        }
    }
}

const GRUND: Color32 = Color32::from_rgb(14, 22, 30);
const RASTER: Color32 = Color32::from_rgb(40, 52, 64);
const THT: Color32 = Color32::from_rgb(214, 170, 60);
const SMD: Color32 = Color32::from_rgb(200, 60, 52);
pub(crate) const DRUCK: Color32 = Color32::from_rgb(242, 238, 190);
pub(crate) const UMRISS: Color32 = Color32::from_rgb(130, 140, 150);
pub(crate) const COURTYARD: Color32 = Color32::from_rgb(200, 90, 220);

/// Footprint in eine Fläche `groesse` zeichnen. Gibt Pixel pro mm zurück.
pub fn footprint_bild(ui: &mut egui::Ui, fp: &Footprint, groesse: Vec2, ebenen: Ebenen) -> f32 {
    let (rect, _) = ui.allocate_exact_size(groesse, Sense::hover());
    let maler = ui.painter_at(rect);
    maler.rect_filled(rect, 4.0, GRUND);

    let (a, b) = fp.grenzen();
    let (x0, y0, x1, y1) = (a.x.als_mm(), a.y.als_mm(), b.x.als_mm(), b.y.als_mm());
    let breite = (x1 - x0).max(1.0) as f32;
    let hoehe = (y1 - y0).max(1.0) as f32;
    let platz = rect.shrink(28.0);
    let massstab = (platz.width() / breite).min(platz.height() / hoehe);
    let mitte = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let zu_bild = |p: Punkt| {
        Pos2::new(
            rect.center().x + (p.x.als_mm() - mitte.0) as f32 * massstab,
            rect.center().y + (p.y.als_mm() - mitte.1) as f32 * massstab,
        )
    };

    // Raster 1 mm (bei kleinem Maßstab 2,54 mm wäre zu dicht → nur ab 6 px)
    if massstab >= 6.0 {
        let ursprung = zu_bild(Punkt::default());
        let mut x = ursprung.x - ((ursprung.x - rect.left()) / massstab).floor() * massstab;
        while x < rect.right() {
            let mut y = ursprung.y - ((ursprung.y - rect.top()) / massstab).floor() * massstab;
            while y < rect.bottom() {
                maler.circle_filled(Pos2::new(x, y), 0.8, RASTER);
                y += massstab;
            }
            x += massstab;
        }
        // Ursprung als kleines Kreuz
        let k = 5.0;
        let s = Stroke::new(1.0_f32, RASTER.gamma_multiply(2.0));
        maler.line_segment([ursprung - Vec2::X * k, ursprung + Vec2::X * k], s);
        maler.line_segment([ursprung - Vec2::Y * k, ursprung + Vec2::Y * k], s);
    }

    if ebenen.courtyard {
        let r = Rect::from_two_pos(zu_bild(fp.courtyard.0), zu_bild(fp.courtyard.1));
        maler.rect_stroke(r, 0.0, Stroke::new(1.0_f32, COURTYARD), StrokeKind::Middle);
    }
    if ebenen.umriss {
        let s = Stroke::new(1.0_f32, UMRISS);
        for f in &fp.umriss {
            form_malen(&maler, f, &zu_bild, massstab, s);
        }
    }
    for p in &fp.pads {
        pad_malen(&maler, p, &zu_bild, massstab, ebenen.nummern);
    }
    if ebenen.druck {
        let s = Stroke::new((massstab * 0.15).clamp(1.0, 3.0), DRUCK);
        for f in &fp.druck {
            form_malen(&maler, f, &zu_bild, massstab, s);
        }
    }
    // Maßstabs-Balken 1 mm unten links
    let start = Pos2::new(rect.left() + 10.0, rect.bottom() - 10.0);
    let s = Stroke::new(2.0_f32, UMRISS);
    maler.line_segment([start, start + Vec2::X * massstab], s);
    maler.text(
        start + Vec2::new(massstab + 6.0, 0.0),
        Align2::LEFT_CENTER,
        "1 mm",
        FontId::proportional(11.0),
        UMRISS,
    );
    massstab
}

/// Ein Pad mit Bohrung und Nummer.
pub(crate) fn pad_malen(
    maler: &egui::Painter,
    p: &Pad,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
    nummer: bool,
) {
    let farbe = if p.art.ist_smd() { SMD } else { THT };
    let (a, b) = p.grenzen();
    let r = Rect::from_two_pos(zu_bild(a), zu_bild(b));
    let kurz = r.width().min(r.height());
    match p.form {
        PadForm::Rund => {
            maler.circle_filled(r.center(), r.width() / 2.0, farbe);
        }
        PadForm::Rechteck => {
            maler.rect_filled(r, 0.0, farbe);
        }
        PadForm::Oval => {
            maler.rect_filled(r, kurz / 2.0, farbe);
        }
        PadForm::Abgerundet => {
            maler.rect_filled(r, kurz * 0.25, farbe);
        }
    }
    let bohrung = p.art.bohrung().als_mm() as f32 * massstab;
    if bohrung > 0.0 {
        maler.circle_filled(r.center(), bohrung / 2.0, GRUND);
    }
    let schrift = (kurz * 0.45).min(16.0);
    if nummer && schrift >= 7.0 {
        maler.text(
            r.center(),
            Align2::CENTER_CENTER,
            &p.nummer,
            FontId::proportional(schrift),
            Color32::WHITE,
        );
    }
}

/// Eine Grafik-Form (Druck oder Umriss) als Linie.
pub(crate) fn form_malen(
    maler: &egui::Painter,
    f: &Form,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
    s: Stroke,
) {
    match f {
        Form::Kreis { mitte, radius } => {
            maler.circle_stroke(zu_bild(*mitte), radius.als_mm() as f32 * massstab, s);
        }
        Form::Scheibe { mitte, radius } => {
            maler.circle_filled(zu_bild(*mitte), radius.als_mm() as f32 * massstab, s.color);
        }
        Form::Text {
            position,
            text,
            hoehe,
        } => {
            maler.text(
                zu_bild(*position),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional((hoehe.als_mm() as f32 * massstab).max(8.0)),
                s.color,
            );
        }
        Form::Flaeche { punkte } => {
            let pts = punkte.iter().map(|p| zu_bild(*p)).collect();
            maler.add(Shape::convex_polygon(pts, s.color, s));
        }
        // Linie, Rechteck, Bogen: als Linienzug
        _ => {
            let pts = f.umriss().into_iter().map(zu_bild).collect();
            maler.add(Shape::line(pts, s));
        }
    }
}
