//! Zeichensatz einer Katalog-Datei nach UTF-8 umwandeln (während des Lesens).
//!
//! - UTF-16: am Anfang erkennbar (BOM)
//! - XML: steht in der ersten Zeile (`encoding="ISO-8859-1"`)
//! - sonst: UTF-8, solange es passt. Kommt ein Zeichen, das in UTF-8 nicht geht,
//!   ist es ab dort Windows-1252 (typisch für CSV aus Excel).

use std::io::{self, Read};

use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};

const STUECK: usize = 64 * 1024;

enum Art {
    /// UTF-8 prüfen, sonst Windows-1252
    Probieren,
    Fest(encoding_rs::Decoder),
}

/// Liest beliebigen Text und gibt UTF-8 aus.
pub(super) struct NachUtf8<R> {
    quelle: R,
    art: Art,
    /// Gelesen, aber noch nicht umgewandelt
    roh: Vec<u8>,
    /// Umgewandelt, ab `pos` noch nicht abgeholt
    fertig: Vec<u8>,
    pos: usize,
    ende: bool,
}

impl<R: Read> NachUtf8<R> {
    pub(super) fn neu(mut quelle: R) -> io::Result<NachUtf8<R>> {
        // Anfang für die Erkennung lesen
        let mut roh = Vec::new();
        quelle.by_ref().take(1024).read_to_end(&mut roh)?;
        let kodierung = match Encoding::for_bom(&roh) {
            Some((k, laenge)) => {
                roh.drain(..laenge);
                k
            }
            None => angegeben(&roh).unwrap_or(UTF_8),
        };
        let art = if kodierung == UTF_8 {
            Art::Probieren
        } else {
            Art::Fest(kodierung.new_decoder_without_bom_handling())
        };
        Ok(NachUtf8 {
            quelle,
            art,
            roh,
            fertig: Vec::new(),
            pos: 0,
            ende: false,
        })
    }

    /// Nächstes Stück lesen und umwandeln.
    fn nachladen(&mut self) -> io::Result<()> {
        self.fertig.clear();
        self.pos = 0;
        let n = self
            .quelle
            .by_ref()
            .take(STUECK as u64)
            .read_to_end(&mut self.roh)?;
        self.ende = n == 0;
        if matches!(self.art, Art::Probieren) {
            match std::str::from_utf8(&self.roh) {
                Ok(_) => std::mem::swap(&mut self.fertig, &mut self.roh),
                Err(e) => {
                    let gut = e.valid_up_to();
                    self.fertig.extend_from_slice(&self.roh[..gut]);
                    self.roh.drain(..gut);
                    // Zeichen nur am Stückende abgeschnitten? Dann weiterlesen.
                    if e.error_len().is_some() || self.ende {
                        self.art = Art::Fest(WINDOWS_1252.new_decoder_without_bom_handling());
                    }
                }
            }
        }
        if let Art::Fest(d) = &mut self.art {
            let mut text = String::new();
            let platz = d
                .max_utf8_buffer_length(self.roh.len())
                .ok_or(io::ErrorKind::InvalidData)?;
            text.reserve(platz);
            let _ = d.decode_to_string(&self.roh, &mut text, self.ende);
            self.fertig.extend_from_slice(text.as_bytes());
            self.roh.clear();
        }
        Ok(())
    }
}

/// Zeichensatz aus der XML-Kopfzeile, z. B. `encoding="ISO-8859-1"`.
fn angegeben(anfang: &[u8]) -> Option<&'static Encoding> {
    if !anfang.starts_with(b"<?xml") {
        return None;
    }
    let ende = anfang.iter().position(|b| *b == b'>')?;
    let zeile = String::from_utf8_lossy(&anfang[..ende]);
    let ab = zeile.split_once("encoding")?.1.trim_start();
    let ab = ab.strip_prefix('=')?.trim_start();
    let zeichen = ab.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let name = ab[1..].split(zeichen).next()?;
    // UTF-16 ohne BOM kann hier nicht stehen, die Zeile wäre sonst nicht lesbar
    Encoding::for_label(name.as_bytes()).filter(|k| k.is_ascii_compatible())
}

impl<R: Read> Read for NachUtf8<R> {
    fn read(&mut self, ziel: &mut [u8]) -> io::Result<usize> {
        while self.pos == self.fertig.len() {
            if self.ende {
                return Ok(0);
            }
            self.nachladen()?;
        }
        let n = ziel.len().min(self.fertig.len() - self.pos);
        ziel[..n].copy_from_slice(&self.fertig[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
