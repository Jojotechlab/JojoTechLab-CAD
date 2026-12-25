//! `blatt_bild`: ein Blatt als PNG-Bild, damit Claude den Plan sehen kann.
//!
//! Gezeichnet wird mit `ecad_io::png` (gleicher Inhalt wie im PDF-Export).

use ecad_io::png::malen;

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
    }

    #[test]
    fn beispiel_wird_png() {
        let (p, _) = ecad_lib::beispiel::schalter_lampe();
        let png = blatt_png(&p, 1, 2.0).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(blatt_png(&p, 99, 2.0).is_err());
    }
}
