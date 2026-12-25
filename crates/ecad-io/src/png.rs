//! Blatt als PNG-Bild: gleicher Inhalt wie im PDF, gemalt mit tiny-skia.
//! Schrift: Ubuntu Light (kommt mit egui mit, Ubuntu Font Licence).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use ecad_core::blattbild::{Blattbild, Element, Rgb, Senkrecht, Waagerecht};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

fn farbe((r, g, b): Rgb) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(r, g, b, 255));
    p.anti_alias = true;
    p
}

/// Blattbild in ein PNG malen (weißes Papier).
pub fn malen(bild: &Blattbild, s: f32) -> Result<Vec<u8>, String> {
    let w = (bild.breite_mm as f32 * s).ceil() as u32;
    let h = (bild.hoehe_mm as f32 * s).ceil() as u32;
    let mut pm = Pixmap::new(w.max(1), h.max(1)).ok_or("Bild zu groß")?;
    pm.fill(Color::WHITE);
    let t = Transform::from_scale(s, s);
    let schrift = FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT)
        .map_err(|e| format!("Schrift: {e}"))?;
    for e in &bild.elemente {
        match e {
            Element::Linie {
                punkte,
                breite,
                farbe: f,
                geschlossen,
                fuellung,
            } => {
                let mut pb = PathBuilder::new();
                for (i, (x, y)) in punkte.iter().enumerate() {
                    let (x, y) = (*x as f32, *y as f32);
                    if i == 0 {
                        pb.move_to(x, y)
                    } else {
                        pb.line_to(x, y)
                    }
                }
                if *geschlossen {
                    pb.close();
                }
                let Some(pfad) = pb.finish() else { continue };
                if let Some(fu) = fuellung {
                    pm.fill_path(&pfad, &farbe(*fu), FillRule::Winding, t, None);
                }
                pm.stroke_path(&pfad, &farbe(*f), &strich(*breite, s), t, None);
            }
            Element::Kreis {
                mitte,
                radius,
                breite,
                farbe: f,
                fuellung,
            } => {
                let Some(pfad) =
                    PathBuilder::from_circle(mitte.0 as f32, mitte.1 as f32, *radius as f32)
                else {
                    continue;
                };
                if let Some(fu) = fuellung {
                    pm.fill_path(&pfad, &farbe(*fu), FillRule::Winding, t, None);
                }
                if let Some(f) = f {
                    pm.stroke_path(&pfad, &farbe(*f), &strich(*breite, s), t, None);
                }
            }
            Element::Text {
                position,
                text,
                hoehe,
                farbe: f,
                waagerecht,
                senkrecht,
            } => {
                let pos = (position.0 as f32 * s, position.1 as f32 * s);
                text_malen(
                    &mut pm,
                    &schrift,
                    text,
                    pos,
                    *hoehe as f32 * s,
                    *f,
                    *waagerecht,
                    *senkrecht,
                );
            }
            Element::Bild {
                position,
                breite,
                hoehe,
                png,
            } => {
                // Logo: PNG lesen und in den Rahmen strecken (kaputtes Bild = weglassen)
                let Some(logo) =
                    crate::bild::aus_base64(png).and_then(|d| Pixmap::decode_png(&d).ok())
                else {
                    continue;
                };
                let sx = *breite as f32 * s / logo.width().max(1) as f32;
                let sy = *hoehe as f32 * s / logo.height().max(1) as f32;
                let (x, y) = (position.0 as f32 * s, position.1 as f32 * s);
                let lt = Transform::from_row(sx, 0.0, 0.0, sy, x, y);
                let farbe = tiny_skia::PixmapPaint::default();
                pm.draw_pixmap(0, 0, logo.as_ref(), &farbe, lt, None);
            }
        }
    }
    pm.encode_png().map_err(|e| format!("PNG: {e}"))
}

/// Strich mit Mindestbreite: dünne Linien sollen sichtbar bleiben.
fn strich(breite_mm: f64, s: f32) -> Stroke {
    Stroke {
        width: (breite_mm as f32).max(0.7 / s),
        ..Stroke::default()
    }
}

/// Text Zeichen für Zeichen malen (Pixel-Abdeckung aus ab_glyph).
#[allow(clippy::too_many_arguments)]
fn text_malen(
    pm: &mut Pixmap,
    schrift: &FontRef,
    text: &str,
    (x, y): (f32, f32),
    hoehe_px: f32,
    f: Rgb,
    w: Waagerecht,
    sk: Senkrecht,
) {
    let sf = schrift.as_scaled(PxScale::from(hoehe_px.max(1.0)));
    let breite: f32 = text.chars().map(|c| sf.h_advance(sf.glyph_id(c))).sum();
    let mut stift = match w {
        Waagerecht::Links => x,
        Waagerecht::Mitte => x - breite / 2.0,
        Waagerecht::Rechts => x - breite,
    };
    // Grundlinie aus Ober- und Unterlänge
    let (oben, unten) = (sf.ascent(), sf.descent());
    let grundlinie = match sk {
        Senkrecht::Oben => y + oben,
        Senkrecht::Mitte => y + (oben + unten) / 2.0,
        Senkrecht::Unten => y + unten,
    };
    let (bw, bh) = (pm.width() as i32, pm.height() as i32);
    for c in text.chars() {
        let id = sf.glyph_id(c);
        let g = id.with_scale_and_position(sf.scale(), ab_glyph::point(stift, grundlinie));
        stift += sf.h_advance(id);
        let Some(umriss) = schrift.outline_glyph(g) else {
            continue;
        };
        let r = umriss.px_bounds();
        let daten = pm.pixels_mut();
        umriss.draw(|gx, gy, deckung| {
            let (px, py) = (r.min.x as i32 + gx as i32, r.min.y as i32 + gy as i32);
            if px < 0 || py < 0 || px >= bw || py >= bh || deckung <= 0.0 {
                return;
            }
            let i = (py * bw + px) as usize;
            let alt = daten[i].demultiply();
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * deckung.min(1.0)) as u8;
            daten[i] = tiny_skia::ColorU8::from_rgba(
                mix(alt.red(), f.0),
                mix(alt.green(), f.1),
                mix(alt.blue(), f.2),
                255,
            )
            .premultiply();
        });
    }
}
