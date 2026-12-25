//! Bilder im PDF: jedes Logo einmal ablegen, alle Seiten verweisen darauf.

use std::collections::BTreeMap;

use ecad_core::blattbild::{Blattbild, Element};

use crate::bild::pixel;

/// Bild-Objekte, geordnet nach ihrem PNG-Text.
pub(super) struct Bilder<'a> {
    objekte: BTreeMap<&'a str, (usize, Vec<u8>)>,
}

impl<'a> Bilder<'a> {
    /// Alle Bilder der Blätter; Objektnummern ab `erste`. Kaputte Bilder fallen weg.
    pub fn sammeln(blaetter: &'a [Blattbild], erste: usize) -> Self {
        let alle: std::collections::BTreeSet<&str> = blaetter
            .iter()
            .flat_map(|b| &b.elemente)
            .filter_map(|e| match e {
                Element::Bild { png, .. } => Some(png.as_str()),
                _ => None,
            })
            .collect();
        let objekte = alle
            .into_iter()
            .filter_map(|png| Some((png, objekt(png)?)))
            .enumerate()
            .map(|(i, (png, daten))| (png, (erste + i, daten)))
            .collect();
        Bilder { objekte }
    }

    pub fn anzahl(&self) -> usize {
        self.objekte.len()
    }

    /// Name im Seiteninhalt, z. B. "B7".
    pub fn name(&self, png: &str) -> Option<String> {
        self.objekte.get(png).map(|(nr, _)| format!("B{nr}"))
    }

    /// Eintrag für die Seite: " /XObject << /B7 7 0 R >>", leer ohne Bilder.
    pub fn verweise(&self) -> String {
        if self.objekte.is_empty() {
            return String::new();
        }
        let liste: String = self
            .objekte
            .values()
            .map(|(nr, _)| format!("/B{nr} {nr} 0 R "))
            .collect();
        format!(" /XObject << {liste}>>")
    }

    pub fn objekte(&self) -> impl Iterator<Item = (usize, &[u8])> {
        self.objekte.values().map(|(nr, d)| (*nr, d.as_slice()))
    }
}

/// Bild als PDF-Objekt: RGB, durchsichtige Stellen auf Weiß gerechnet, gepackt.
fn objekt(png: &str) -> Option<Vec<u8>> {
    let p = pixel(png)?;
    let rgb: Vec<u8> = p
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|q| {
            let a = q[3] as u32;
            [q[0], q[1], q[2]].map(|k| ((k as u32 * a + 255 * (255 - a)) / 255) as u8)
        })
        .collect();
    let daten = miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6);
    let mut o = format!(
        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB \
         /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
        p.breite,
        p.hoehe,
        daten.len()
    )
    .into_bytes();
    o.extend(daten);
    o.extend(b"\nendstream");
    Some(o)
}
