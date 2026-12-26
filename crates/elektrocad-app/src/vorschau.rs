//! Kleine Vorschaubilder von Symbolen (für Listen und Auswahl).

use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

use ecad_core::{Form, Punkt, SymbolDef};

/// Eingebautes Symbol nach Name (auch wenn es noch nicht im Projekt ist).
pub fn eingebaut(name: &str) -> Option<&'static SymbolDef> {
    static ALLE: std::sync::OnceLock<ecad_core::Projekt> = std::sync::OnceLock::new();
    ALLE.get_or_init(|| {
        let mut p = ecad_core::Projekt::neu("");
        modul_haus::symbole_hinzufuegen(&mut p);
        modul_schrank::symbole_hinzufuegen(&mut p);
        for s in ecad_lib::grundsymbole() {
            // Gibt es den Namen schon, gilt das Symbol aus dem Modul
            let _ = p.symbol_hinzufuegen(s);
        }
        p
    })
    .symbole
    .get(name)
}

/// Symbol in ein Quadrat der Kantenlänge `groesse` (Pixel) zeichnen.
/// Pins sind kleine Punkte. Gibt die Antwort zurück (z. B. für Klicks).
pub fn symbol_vorschau(
    ui: &mut egui::Ui,
    symbol: Option<&SymbolDef>,
    groesse: f32,
) -> egui::Response {
    let (rect, antwort) = ui.allocate_exact_size(Vec2::splat(groesse), Sense::click());
    if !ui.is_rect_visible(rect) {
        return antwort;
    }
    let maler = ui.painter_at(rect);
    let hell = ui.visuals().dark_mode;
    let hintergrund = if hell {
        Color32::from_gray(235)
    } else {
        Color32::WHITE
    };
    let tinte = Color32::from_gray(20);
    maler.rect_filled(rect, 3.0, hintergrund);
    maler.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0_f32, Color32::from_gray(120)),
        StrokeKind::Inside,
    );
    let Some(symbol) = symbol else {
        maler.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "?",
            FontId::proportional(groesse * 0.5),
            tinte,
        );
        return antwort;
    };

    // Grenzen von Grafik und Pins
    let mut punkte: Vec<Punkt> = symbol.pins.iter().map(|p| p.position).collect();
    for f in &symbol.grafik {
        let (a, b) = f.grenzen();
        punkte.push(a);
        punkte.push(b);
    }
    if punkte.is_empty() {
        return antwort;
    }
    let mm = |p: Punkt| (p.x.als_mm() as f32, p.y.als_mm() as f32);
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &punkte {
        let (x, y) = mm(*p);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    // Maßstab: passt in das Quadrat mit Rand
    let rand = groesse * 0.12;
    let platz = groesse - 2.0 * rand;
    let breite = (x1 - x0).max(1.0);
    let hoehe = (y1 - y0).max(1.0);
    let massstab = platz / breite.max(hoehe);
    let mitte_welt = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let zu_bild = |p: Punkt| {
        let (x, y) = mm(p);
        Pos2::new(
            rect.center().x + (x - mitte_welt.0) * massstab,
            rect.center().y + (y - mitte_welt.1) * massstab,
        )
    };
    let strich = Stroke::new((massstab * 0.35).clamp(1.0, 2.0), tinte);
    for f in &symbol.grafik {
        match f {
            Form::Linie { punkte } => {
                maler.add(egui::Shape::line(
                    punkte.iter().map(|p| zu_bild(*p)).collect(),
                    strich,
                ));
            }
            Form::Rechteck { a, b } => {
                let r = Rect::from_two_pos(zu_bild(*a), zu_bild(*b));
                maler.rect_stroke(r, 0.0, strich, StrokeKind::Middle);
            }
            Form::Kreis { mitte, radius } => {
                let r = radius.als_mm() as f32 * massstab;
                maler.circle_stroke(zu_bild(*mitte), r, strich);
            }
            Form::Text {
                position,
                text,
                hoehe,
            } => {
                let px = hoehe.als_mm() as f32 * massstab;
                if px >= 6.0 {
                    maler.text(
                        zu_bild(*position),
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(px),
                        tinte,
                    );
                }
            }
            Form::Bogen { .. } => {
                maler.add(egui::Shape::line(
                    f.umriss().iter().map(|p| zu_bild(*p)).collect(),
                    strich,
                ));
            }
            Form::Flaeche { punkte } => {
                maler.add(egui::Shape::convex_polygon(
                    punkte.iter().map(|p| zu_bild(*p)).collect(),
                    tinte,
                    strich,
                ));
            }
            Form::Scheibe { mitte: c, radius } => {
                maler.circle_filled(zu_bild(*c), radius.als_mm() as f32 * massstab, tinte);
            }
        }
    }
    // Anschlüsse als rote Punkte
    let pin_farbe = Color32::from_rgb(200, 40, 40);
    for p in &symbol.pins {
        maler.circle_filled(
            zu_bild(p.position),
            (massstab * 0.5).clamp(1.5, 3.0),
            pin_farbe,
        );
    }
    antwort
}

#[cfg(test)]
mod tests {
    #[test]
    fn alle_leisten_haben_bilder() {
        let leisten: [&[(&str, &str)]; 5] = [
            &modul_haus::PALETTE,
            &modul_haus::STROMLAUFPLAN,
            &modul_haus::bastel::BASTEL,
            &modul_schrank::STEUERUNG,
            &modul_schrank::HAUPTSTROM,
        ];
        for (name, _) in leisten.into_iter().flatten() {
            assert!(super::eingebaut(name).is_some(), "{name}");
        }
    }
}
