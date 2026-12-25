//! Bilder (Logo) fürs Formblatt: PNG/JPG lesen, verkleinern, als Text ablegen.

use ecad_core::formblatt::Bild;
use image::{DynamicImage, ImageFormat, imageops::FilterType};

/// Längste Kante in Pixeln. Reicht für ein Logo im Druck und hält die Datei klein.
const MAX_KANTE: u32 = 800;

/// Bilddatei (PNG oder JPG) für das Formblatt vorbereiten.
pub fn aus_datei(daten: &[u8]) -> Result<Bild, String> {
    let bild = image::load_from_memory(daten)
        .map_err(|_| "Das Bild ist nicht lesbar. Bitte PNG oder JPG nehmen.".to_string())?;
    let bild = if bild.width().max(bild.height()) > MAX_KANTE {
        bild.resize(MAX_KANTE, MAX_KANTE, FilterType::Lanczos3)
    } else {
        bild
    };
    let mut png = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(bild.to_rgba8())
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|e| format!("Bild umwandeln: {e}"))?;
    Ok(Bild {
        breite: bild.width(),
        hoehe: bild.height(),
        png: base64(png.get_ref()),
    })
}

/// Fertige Pixel: Breite, Höhe, RGBA.
pub struct Pixel {
    pub breite: u32,
    pub hoehe: u32,
    pub rgba: Vec<u8>,
}

/// Bild aus der Projektdatei in Pixel wandeln. `None` = kaputte Daten.
pub fn pixel(png: &str) -> Option<Pixel> {
    let daten = aus_base64(png)?;
    let b = image::load_from_memory_with_format(&daten, ImageFormat::Png)
        .ok()?
        .to_rgba8();
    Some(Pixel {
        breite: b.width(),
        hoehe: b.height(),
        rgba: b.into_raw(),
    })
}

const ZEICHEN: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Bytes als Base64-Text.
fn base64(daten: &[u8]) -> String {
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for d in daten.chunks(3) {
        let n = (d[0] as u32) << 16
            | (d.get(1).copied().unwrap_or(0) as u32) << 8
            | d.get(2).copied().unwrap_or(0) as u32;
        for i in 0..4 {
            if i <= d.len() {
                aus.push(ZEICHEN[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                aus.push('=');
            }
        }
    }
    aus
}

/// Base64-Text zurück in Bytes. `None` bei falschen Zeichen.
pub(crate) fn aus_base64(text: &str) -> Option<Vec<u8>> {
    let mut aus = Vec::with_capacity(text.len() / 4 * 3);
    let (mut puffer, mut bits) = (0u32, 0);
    for z in text.trim_end_matches('=').bytes() {
        let wert = ZEICHEN.iter().position(|x| *x == z)? as u32;
        puffer = (puffer << 6 | wert) & 0xFF_FFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            aus.push((puffer >> bits) as u8);
        }
    }
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_hin_und_zurueck() {
        for (roh, text) in [("", ""), ("M", "TQ=="), ("Ma", "TWE="), ("Man", "TWFu")] {
            assert_eq!(base64(roh.as_bytes()), text);
            assert_eq!(aus_base64(text).unwrap(), roh.as_bytes());
        }
        let alle: Vec<u8> = (0..=255).collect();
        assert_eq!(aus_base64(&base64(&alle)).unwrap(), alle);
        assert!(aus_base64("ä").is_none());
    }

    #[test]
    fn grosses_bild_wird_klein_und_bleibt_lesbar() {
        let gross = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            1600,
            400,
            image::Rgb([200, 10, 10]),
        ));
        for format in [ImageFormat::Png, ImageFormat::Jpeg] {
            let mut datei = std::io::Cursor::new(Vec::new());
            gross.write_to(&mut datei, format).unwrap();
            let b = aus_datei(datei.get_ref()).unwrap();
            assert_eq!((b.breite, b.hoehe), (800, 200));
            let p = pixel(&b.png).unwrap();
            assert_eq!((p.breite, p.hoehe, p.rgba.len()), (800, 200, 800 * 200 * 4));
            assert!(p.rgba[0] > 190 && p.rgba[3] == 255);
        }
        assert!(aus_datei(b"kein Bild").is_err());
        assert!(pixel("TWFu").is_none());
    }
}
