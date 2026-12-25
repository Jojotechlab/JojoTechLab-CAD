//! Kupfer zeichnen: Leiterbahnen (oben rot, unten blau, innen grün/orange) und Vias.
//!
//! Die aktive Lage ist kräftig, andere Lagen blasser.

use eframe::egui;
use egui::{Color32, Pos2, Stroke};

use ecad_core::{Kupferlage, Leiterbahn, Platine, Punkt};

/// Farbe einer Kupferlage.
pub fn lagen_farbe(lage: Kupferlage) -> Color32 {
    match lage {
        Kupferlage::Oben => Color32::from_rgb(210, 60, 50),
        Kupferlage::Innen1 => Color32::from_rgb(200, 160, 40),
        Kupferlage::Innen2 => Color32::from_rgb(60, 170, 90),
        Kupferlage::Unten => Color32::from_rgb(60, 110, 230),
    }
}

/// Eine Bahn als Linienzug mit runden Enden.
pub fn bahn_malen(
    maler: &egui::Painter,
    punkte: &[Punkt],
    breite_mm: f64,
    farbe: Color32,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
) {
    let w = (breite_mm as f32 * massstab).max(1.0);
    for p in punkte.windows(2) {
        maler.line_segment([zu_bild(p[0]), zu_bild(p[1])], Stroke::new(w, farbe));
    }
    for p in punkte {
        maler.circle_filled(zu_bild(*p), w / 2.0, farbe);
    }
}

/// Alle Bahnen einer Lage.
pub fn bahnen_malen(
    maler: &egui::Painter,
    platine: &Platine,
    lage: Kupferlage,
    aktiv: Kupferlage,
    auswahl: Option<usize>,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
) {
    let farbe = lagen_farbe(lage);
    let farbe = if lage == aktiv {
        farbe
    } else {
        farbe.gamma_multiply(0.45)
    };
    for (i, b) in platine.bahnen.iter().enumerate() {
        if b.lage != lage {
            continue;
        }
        let f = if auswahl == Some(i) {
            Color32::WHITE
        } else {
            farbe
        };
        bahn_malen(maler, &b.punkte, b.breite.als_mm(), f, zu_bild, massstab);
    }
}

/// Vias: goldener Ring mit Bohrung.
pub fn vias_malen(
    maler: &egui::Painter,
    platine: &Platine,
    auswahl: Option<usize>,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
) {
    for (i, v) in platine.vias.iter().enumerate() {
        let m = zu_bild(v.position);
        let r = (v.durchmesser.als_mm() as f32 * massstab / 2.0).max(2.0);
        let ring = if auswahl == Some(i) {
            Color32::WHITE
        } else {
            Color32::from_rgb(200, 180, 120)
        };
        maler.circle_filled(m, r, ring);
        let b = (v.bohrung.als_mm() as f32 * massstab / 2.0).max(1.0);
        maler.circle_filled(m, b, crate::platine_bild::GRUND);
    }
}

/// Lagen in Zeichen-Reihenfolge: die aktive zuletzt (oben drauf).
pub fn zeichen_reihenfolge(platine: &Platine, aktiv: Kupferlage) -> Vec<Kupferlage> {
    let mut l: Vec<Kupferlage> = Kupferlage::alle(platine.lagen)
        .into_iter()
        .rev()
        .filter(|x| *x != aktiv)
        .collect();
    l.push(aktiv);
    l
}

/// Leiterbahn, die gerade gezeichnet wird (Vorschau).
pub fn vorschau_malen(
    maler: &egui::Painter,
    b: &Leiterbahn,
    zu_bild: &dyn Fn(Punkt) -> Pos2,
    massstab: f32,
) {
    let farbe = lagen_farbe(b.lage).gamma_multiply(0.8);
    bahn_malen(
        maler,
        &b.punkte,
        b.breite.als_mm(),
        farbe,
        zu_bild,
        massstab,
    );
}
