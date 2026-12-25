//! Platine zeichnen: Umriss, Footprints (oben/unten), Kennzeichen, Luftlinien.
//!
//! Farben: Oberseite gold/hellgelb, Unterseite blau/violett und blasser.
//! Markiertes Teil = weißer Rahmen, Teil mit Fehler = roter Rahmen.

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};

use ecad_core::{Pad, Platine, Punkt};
use modul_platine::platzieren::sperrflaeche;

use crate::footprint_bild::{COURTYARD, DRUCK, UMRISS, form_malen, pad_malen};
use crate::platine_kupfer_bild::{bahnen_malen, vias_malen, zeichen_reihenfolge};
use crate::platine_rechnung::PlatinenRechnung;

pub(crate) const GRUND: Color32 = Color32::from_rgb(14, 22, 30);
const PLATTE: Color32 = Color32::from_rgb(22, 60, 40);
const KANTE: Color32 = Color32::from_rgb(230, 210, 80);
const LUFT: Color32 = Color32::from_rgb(120, 200, 255);
const DRUCK_UNTEN: Color32 = Color32::from_rgb(190, 150, 240);
const SMD_UNTEN: Color32 = Color32::from_rgb(70, 110, 220);
const FEHLER: Color32 = Color32::from_rgb(240, 70, 60);

/// Was hervorgehoben wird.
pub struct Markierung<'a> {
    /// Markiertes Teil (Index)
    pub auswahl: Option<usize>,
    /// Markierte Leiterbahn / markiertes Via (Index)
    pub bahn: Option<usize>,
    pub via: Option<usize>,
    /// Aktive Kupferlage (kräftig gezeichnet)
    pub lage: ecad_core::Kupferlage,
    /// Kennzeichen von Teilen mit Platzierungs-Fehler
    pub fehler: &'a [&'a str],
}

/// Ansicht, die alles einpasst: (Mitte in mm, Pixel pro mm).
pub fn einpassen(platine: &Platine, rect: Rect) -> ((f64, f64), f32) {
    let (mut min, mut max) = platine.umriss;
    for t in &platine.teile {
        if let Some(fp) = platine.footprint_von(t) {
            let (a, b) = sperrflaeche(t, fp);
            min = Punkt::neu(min.x.min(a.x), min.y.min(a.y));
            max = Punkt::neu(max.x.max(b.x), max.y.max(b.y));
        }
    }
    let platz = rect.shrink(24.0);
    let breite = (max.x - min.x).als_mm().max(1.0) as f32;
    let hoehe = (max.y - min.y).als_mm().max(1.0) as f32;
    let massstab = (platz.width() / breite).min(platz.height() / hoehe);
    let mitte = (
        (min.x.als_mm() + max.x.als_mm()) / 2.0,
        (min.y.als_mm() + max.y.als_mm()) / 2.0,
    );
    (mitte, massstab)
}

/// Platine malen. `zu_bild` rechnet mm → Bildschirm.
pub fn platine_malen(
    maler: &egui::Painter,
    platine: &Platine,
    rechnung: &PlatinenRechnung,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
    markierung: &Markierung<'_>,
) {
    maler.rect_filled(maler.clip_rect(), 4.0, GRUND);
    // Leiterplatte mit Kante
    let platte = Rect::from_two_pos(zu_bild(platine.umriss.0), zu_bild(platine.umriss.1));
    maler.rect_filled(platte, 0.0, PLATTE);
    maler.rect_stroke(platte, 0.0, Stroke::new(2.0_f32, KANTE), StrokeKind::Middle);
    // Kupferflächen ganz unten, Aussparungen in Plattenfarbe
    crate::platine_flaechen::flaechen_malen(
        maler,
        platine,
        &rechnung.flaechen,
        zu_bild,
        massstab,
        markierung.lage,
        PLATTE,
    );
    let (b, h) = platine.groesse_mm();
    let dicke = platine.dicke.als_mm();
    maler.text(
        platte.left_top() + Vec2::new(4.0, -4.0),
        Align2::LEFT_BOTTOM,
        format!("{b} × {h} mm, {} Lagen, {dicke} mm dick", platine.lagen),
        FontId::proportional(11.0),
        KANTE,
    );

    // Erst Unterseite (blass), dann Oberseite
    for unten in [true, false] {
        for (i, t) in platine.teile.iter().enumerate() {
            if t.unten != unten {
                continue;
            }
            let Some(fp) = platine.footprint_von(t) else {
                continue;
            };
            let lage = t.lage;
            let welt = |p: Punkt| zu_bild(lage.anwenden(p));
            let (a, c) = sperrflaeche(t, fp);
            let feld = Rect::from_two_pos(zu_bild(a), zu_bild(c));
            let fehler = markierung.fehler.contains(&t.kennzeichen.as_str());
            let rahmen = if markierung.auswahl == Some(i) {
                Stroke::new(2.0_f32, Color32::WHITE)
            } else if fehler {
                Stroke::new(1.5_f32, FEHLER)
            } else {
                Stroke::new(1.0_f32, COURTYARD.gamma_multiply(0.6))
            };
            maler.rect_stroke(feld, 0.0, rahmen, StrokeKind::Middle);
            let blass = |c: Color32| if unten { c.gamma_multiply(0.7) } else { c };
            for f in &fp.umriss {
                form_malen(
                    maler,
                    f,
                    &welt,
                    massstab,
                    Stroke::new(1.0_f32, blass(UMRISS)),
                );
            }
            for p in &fp.pads {
                if unten && p.art.ist_smd() {
                    smd_unten(maler, p, &welt);
                } else {
                    pad_malen(maler, p, &welt, massstab, massstab >= 8.0);
                }
            }
            let farbe = if unten { DRUCK_UNTEN } else { DRUCK };
            let druck = Stroke::new((massstab * 0.15).clamp(1.0, 2.0), farbe);
            for f in &fp.druck {
                form_malen(maler, f, &welt, massstab, druck);
            }
            let text = if unten {
                format!("{} (unten)", t.kennzeichen)
            } else {
                t.kennzeichen.clone()
            };
            maler.text(
                Pos2::new(feld.center().x, feld.top() - 2.0),
                Align2::CENTER_BOTTOM,
                text,
                FontId::proportional(12.0),
                farbe,
            );
        }
    }

    // Kupfer: andere Lagen blass, aktive Lage oben drauf, dann Vias
    for l in zeichen_reihenfolge(platine, markierung.lage) {
        bahnen_malen(
            maler,
            platine,
            l,
            markierung.lage,
            markierung.bahn,
            zu_bild,
            massstab,
        );
    }
    vias_malen(maler, platine, markierung.via, zu_bild, massstab);

    // Luftlinien zuletzt (oben drauf)
    for l in &rechnung.linien {
        maler.line_segment(
            [zu_bild(l.von), zu_bild(l.nach)],
            Stroke::new(1.0_f32, LUFT),
        );
    }
}

/// SMD-Pad auf der Unterseite: blau, ohne Nummer.
fn smd_unten(maler: &egui::Painter, p: &Pad, welt: &dyn Fn(Punkt) -> Pos2) {
    let (a, b) = p.grenzen();
    let r = Rect::from_two_pos(welt(a), welt(b));
    maler.rect_filled(r, r.width().min(r.height()) * 0.25, SMD_UNTEN);
}
