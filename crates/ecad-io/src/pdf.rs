//! PDF-Export: eigener kleiner PDF-Schreiber (ohne PDF-Paket).
//!
//! - Jedes Blatt wird eine Seite in echter Papiergröße (A4, A3, …).
//! - Linien, Kreise und Texte als Vektoren (scharf beim Zoomen).
//! - Schrift: Helvetica (in jedem PDF-Programm eingebaut), Umlaute über WinAnsi.
//! - Logos als gepacktes Bild, jedes nur einmal in der Datei.

mod bilder;
mod helvetica;
#[cfg(test)]
mod tests;
mod text;

use ecad_core::blattbild::{Blattbild, Element, Rgb, Senkrecht, Waagerecht};
use std::fmt::Write as _;

pub use text::{text_breite, winansi};

/// Punkt (1/72 Zoll) je Millimeter.
const PT_JE_MM: f64 = 72.0 / 25.4;
/// Kreis als 4 Bézier-Kurven: Abstand der Stützpunkte.
const KAPPA: f64 = 0.552_284_75;

/// Ganzes PDF aus den Blattbildern. `titel` landet in den Dokument-Infos.
pub fn pdf_erzeugen(blaetter: &[Blattbild], titel: &str) -> Vec<u8> {
    let mut pdf = Schreiber::default();
    // 1 Katalog, 2 Seitenbaum, 3 Schrift, 4 Infos; danach je Blatt Seite + Inhalt
    let seiten: Vec<usize> = (0..blaetter.len()).map(|i| 5 + 2 * i).collect();
    pdf.objekt(1, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kinder: String = seiten.iter().map(|n| format!("{n} 0 R ")).collect();
    let baum = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kinder.trim_end(),
        seiten.len()
    );
    pdf.objekt(2, baum.as_bytes());
    pdf.objekt(
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
    let mut info = b"<< /Title ".to_vec();
    info.extend(pdf_text(titel));
    info.extend(b" /Producer (JojoTechLab CAD) >>");
    pdf.objekt(4, &info);

    // Nach den Seiten: Bilder. Jede Seite darf alle benutzen.
    let bilder = bilder::Bilder::sammeln(blaetter, 5 + 2 * blaetter.len());
    // Blätter gleichzeitig schreiben, danach in Reihenfolge anhängen
    let inhalte =
        ecad_core::schnell::parallel(blaetter, blaetter.len() > 3, |b| seiteninhalt(b, &bilder));
    for ((bild, &nr), inhalt) in blaetter.iter().zip(&seiten).zip(&inhalte) {
        let (b, h) = (bild.breite_mm * PT_JE_MM, bild.hoehe_mm * PT_JE_MM);
        let seite = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] \
             /Resources << /Font << /F1 3 0 R >>{} >> /Contents {} 0 R >>",
            zahl(b),
            zahl(h),
            bilder.verweise(),
            nr + 1
        );
        pdf.objekt(nr, seite.as_bytes());
        let mut strom = format!("<< /Length {} >>\nstream\n", inhalt.len()).into_bytes();
        strom.extend(inhalt);
        strom.extend(b"\nendstream");
        pdf.objekt(nr + 1, &strom);
    }
    for (nr, daten) in bilder.objekte() {
        pdf.objekt(nr, daten);
    }
    pdf.fertig(5 + 2 * blaetter.len() + bilder.anzahl())
}

/// Zeichenbefehle für eine Seite.
fn seiteninhalt(bild: &Blattbild, bilder: &bilder::Bilder) -> Vec<u8> {
    let mut s = Vec::new();
    // Weißes Papier, dann Koordinaten: 1 Einheit = 1 mm, y nach unten (wie im Blatt)
    let _ = write!(
        Text(&mut s),
        "1 g 0 0 {} {} re f\n{} 0 0 {} 0 {} cm\n1 J 1 j\n",
        zahl(bild.breite_mm * PT_JE_MM),
        zahl(bild.hoehe_mm * PT_JE_MM),
        zahl(PT_JE_MM),
        zahl(-PT_JE_MM),
        zahl(bild.hoehe_mm * PT_JE_MM),
    );
    for e in &bild.elemente {
        element(&mut s, e, bilder);
    }
    s
}

fn element(s: &mut Vec<u8>, e: &Element, bilder: &bilder::Bilder) {
    let mut t = Text(s);
    match e {
        Element::Linie {
            punkte,
            breite,
            farbe,
            geschlossen,
            fuellung,
        } => {
            let Some((erster, rest)) = punkte.split_first() else {
                return;
            };
            let _ = write!(t, "{} w {} ", zahl(*breite), farbe_rg(*farbe, true));
            if let Some(f) = fuellung {
                let _ = write!(t, "{} ", farbe_rg(*f, false));
            }
            let _ = write!(t, "{} {} m", zahl(erster.0), zahl(erster.1));
            for p in rest {
                let _ = write!(t, " {} {} l", zahl(p.0), zahl(p.1));
            }
            let op = match (geschlossen, fuellung.is_some()) {
                (_, true) => "b",
                (true, false) => "s",
                (false, false) => "S",
            };
            let _ = writeln!(t, " {op}");
        }
        Element::Kreis {
            mitte,
            radius,
            breite,
            farbe,
            fuellung,
        } => {
            if let Some(f) = farbe {
                let _ = write!(t, "{} w {} ", zahl(*breite), farbe_rg(*f, true));
            }
            if let Some(f) = fuellung {
                let _ = write!(t, "{} ", farbe_rg(*f, false));
            }
            kreis(&mut t, *mitte, *radius);
            let op = match (farbe.is_some(), fuellung.is_some()) {
                (true, true) => "b",
                (true, false) => "s",
                (false, _) => "f",
            };
            let _ = writeln!(t, " {op}");
        }
        Element::Text {
            position,
            text,
            hoehe,
            farbe,
            waagerecht,
            senkrecht,
        } => {
            let breite = text_breite(text, *hoehe);
            let x = match waagerecht {
                Waagerecht::Links => position.0,
                Waagerecht::Mitte => position.0 - breite / 2.0,
                Waagerecht::Rechts => position.0 - breite,
            };
            // Grundlinie: Helvetica Oberlänge 0,72, Unterlänge 0,21 der Größe
            let y = match senkrecht {
                Senkrecht::Oben => position.1 + 0.78 * hoehe,
                Senkrecht::Mitte => position.1 + 0.36 * hoehe,
                Senkrecht::Unten => position.1 - 0.22 * hoehe,
            };
            // Textmatrix spiegelt y zurück (Koordinaten zeigen nach unten)
            let _ = write!(
                t,
                "BT {} /F1 {} Tf 1 0 0 -1 {} {} Tm ",
                farbe_rg(*farbe, false),
                zahl(*hoehe),
                zahl(x),
                zahl(y)
            );
            s.extend(pdf_text(text));
            s.extend(b" Tj ET\n");
        }
        Element::Bild {
            position: (x, y),
            breite,
            hoehe,
            png,
        } => {
            // Bilder stehen im PDF auf dem Kopf: Höhe negativ, von unten her
            if let Some(name) = bilder.name(png) {
                let _ = writeln!(
                    t,
                    "q {} 0 0 {} {} {} cm /{name} Do Q",
                    zahl(*breite),
                    zahl(-hoehe),
                    zahl(*x),
                    zahl(y + hoehe)
                );
            }
        }
    }
}

/// Kreis als vier Kurven (ohne Zeichenbefehl am Ende).
fn kreis(t: &mut Text, (x, y): (f64, f64), r: f64) {
    let k = r * KAPPA;
    let _ = write!(t, "{} {} m", zahl(x + r), zahl(y));
    let viertel = [
        (x + r, y + k, x + k, y + r, x, y + r),
        (x - k, y + r, x - r, y + k, x - r, y),
        (x - r, y - k, x - k, y - r, x, y - r),
        (x + k, y - r, x + r, y - k, x + r, y),
    ];
    for (a, b, c, d, e, f) in viertel {
        let _ = write!(
            t,
            " {} {} {} {} {} {} c",
            zahl(a),
            zahl(b),
            zahl(c),
            zahl(d),
            zahl(e),
            zahl(f)
        );
    }
}

/// Farbe als PDF-Befehl: Strich (RG) oder Füllung (rg).
fn farbe_rg((r, g, b): Rgb, strich: bool) -> String {
    let f = |v: u8| zahl(v as f64 / 255.0);
    format!(
        "{} {} {} {}",
        f(r),
        f(g),
        f(b),
        if strich { "RG" } else { "rg" }
    )
}

/// Zahl kurz und ohne unnötige Nullen (z. B. "12.5", "0").
fn zahl(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// Text als PDF-String "( … )" in WinAnsi, Sonderzeichen maskiert.
fn pdf_text(text: &str) -> Vec<u8> {
    let mut aus = vec![b'('];
    for b in winansi(text) {
        match b {
            b'(' | b')' | b'\\' => aus.extend([b'\\', b]),
            32..=126 => aus.push(b),
            _ => aus.extend(format!("\\{b:03o}").into_bytes()),
        }
    }
    aus.push(b')');
    aus
}

/// Hilfe: `write!` direkt in einen Byte-Puffer.
struct Text<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for Text<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

/// Sammelt Objekte und merkt sich ihre Lage für die Querverweis-Tabelle (xref).
#[derive(Default)]
struct Schreiber {
    daten: Vec<u8>,
    lagen: Vec<(usize, usize)>,
}

impl Schreiber {
    fn objekt(&mut self, nr: usize, inhalt: &[u8]) {
        if self.daten.is_empty() {
            // Kopf; zweite Zeile mit Bytes > 127 = Hinweis "Binärdatei"
            self.daten.extend(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        }
        self.lagen.push((nr, self.daten.len()));
        self.daten.extend(format!("{nr} 0 obj\n").into_bytes());
        self.daten.extend(inhalt);
        self.daten.extend(b"\nendobj\n");
    }

    fn fertig(mut self, anzahl: usize) -> Vec<u8> {
        self.lagen.sort();
        let xref = self.daten.len();
        let mut t = format!("xref\n0 {anzahl}\n0000000000 65535 f \n");
        for (_, lage) in &self.lagen {
            let _ = writeln!(t, "{lage:010} 00000 n ");
        }
        let _ = write!(
            t,
            "trailer\n<< /Size {anzahl} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        );
        self.daten.extend(t.into_bytes());
        self.daten
    }
}
