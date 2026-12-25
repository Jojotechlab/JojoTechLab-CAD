//! `blatt_bild`: ein Blatt als PNG-Bild, damit Claude den Plan sehen kann.
//!
//! Gezeichnet wird das Blattbild (gleicher Inhalt wie im PDF-Export) mit
//! tiny-skia. Schrift: Ubuntu Light (kommt mit egui mit, Ubuntu Font Licence).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use ecad_core::blattbild::{Blattbild, Element, Rgb, Senkrecht, Waagerecht};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// Standard-Auflösung: 4 Pixel je mm (A4 quer = 1188 × 840 Pixel).
pub const STANDARD_PX_JE_MM: f32 = 4.0;
/// Größte Auflösung (Bild bleibt unter ca. 5000 Pixel Breite bei A3).
pub const MAX_PX_JE_MM: f32 = 12.0;

/// Blatt `nr` (ab 1) eines Plans als PNG.
pub fn blatt_png(p: &ecad_core::Projekt, nr: usize, px_je_mm: f32) -> Result<Vec<u8>, String> {
    let b = nr
        .checked_sub(1)
        .and_then(|i| p.blaetter.get(i))
        .ok_or_else(|| format!("Blatt {nr} gibt es nicht ({} Blätter)", p.blaetter.len()))?;
    let heute = ecad_core::variablen::heute();
    let bild = ecad_core::blattbild::blattbild(p, b.id, &heute, &modul_haus::ohne_anschlussnummern)
        .ok_or("Blatt fehlt")?;
    malen(&bild, px_je_mm.clamp(1.0, MAX_PX_JE_MM))
}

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
                let Some(logo) = base64_lesen(png).and_then(|d| Pixmap::decode_png(&d).ok()) else {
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

/// Base64 (Standard-Alphabet mit "="), für MCP-Bilder.
pub fn base64(daten: &[u8]) -> String {
    const Z: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for block in daten.chunks(3) {
        let b = [
            block[0],
            *block.get(1).unwrap_or(&0),
            *block.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= block.len() {
                aus.push(Z[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

/// Base64 lesen (Leerzeichen und Zeilenumbrüche erlaubt). `None` = kaputt.
pub fn base64_lesen(text: &str) -> Option<Vec<u8>> {
    let wert = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let zeichen: Vec<u8> = text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
        .collect();
    let mut aus = Vec::with_capacity(zeichen.len() * 3 / 4);
    for block in zeichen.chunks(4) {
        let mut n = 0u32;
        for (i, c) in block.iter().enumerate() {
            n |= u32::from(wert(*c)?) << (18 - 6 * i);
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        aus.extend_from_slice(&bytes[..block.len().saturating_sub(1)]);
    }
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_wie_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        for t in [&b""[..], b"f", b"fo", b"foo", b"foob", b"\x89PNG\r\n"] {
            assert_eq!(base64_lesen(&base64(t)).unwrap(), t);
        }
        assert!(base64_lesen("ab$c").is_none());
    }

    #[test]
    fn beispiel_wird_png() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let png = blatt_png(&p, 1, 2.0).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(blatt_png(&p, 99, 2.0).is_err());
    }
}
