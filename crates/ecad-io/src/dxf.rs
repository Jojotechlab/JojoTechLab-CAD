//! Blatt als DXF (AutoCAD R12, Textformat): Das lesen fast alle CAD-Programme.
//!
//! Maße in mm, y zeigt nach oben. Ebenen (Layer): LINIEN, TEXT, FLAECHEN.
//! Bilder (Logo) gibt es in R12 nicht, dort bleibt ein leerer Rahmen.

use std::fmt::Write;

use ecad_core::blattbild::{Blattbild, Element, Rgb, Senkrecht, Waagerecht};

/// DXF-Farbnummer (ACI). Schwarz ist 7 (dort auf dunklem Grund weiß).
fn farbe((r, g, b): Rgb) -> u8 {
    const FARBEN: [(u8, (i32, i32, i32)); 9] = [
        (7, (0, 0, 0)),
        (1, (255, 0, 0)),
        (2, (230, 200, 0)),
        (3, (0, 160, 0)),
        (4, (0, 190, 190)),
        (5, (0, 60, 225)),
        (6, (255, 0, 255)),
        (34, (130, 70, 20)),
        (8, (130, 130, 130)),
    ];
    let abstand = |(x, y, z): (i32, i32, i32)| {
        let (dx, dy, dz) = (x - r as i32, y - g as i32, z - b as i32);
        dx * dx + dy * dy + dz * dz
    };
    let naechste = FARBEN.iter().min_by_key(|(_, f)| abstand(*f));
    naechste.map_or(7, |(nr, _)| *nr)
}

/// Zeichen, die es in der Codepage nicht gibt, als \\U+XXXX. Umlaute bleiben.
fn dxf_text(t: &str) -> String {
    let mut aus = String::new();
    for c in t.chars() {
        match c {
            ' '..='~' | '\u{a0}'..='\u{ff}' => aus.push(c),
            c if (c as u32) < 32 => aus.push(' '),
            c => {
                let _ = write!(aus, "\\U+{:04X}", c as u32);
            }
        }
    }
    aus
}

struct Schreiber {
    t: String,
    hoehe: f64,
}

impl Schreiber {
    fn code(&mut self, nr: u16, wert: impl std::fmt::Display) {
        let _ = write!(self.t, "{nr}\r\n{wert}\r\n");
    }

    fn zahl(&mut self, nr: u16, wert: f64) {
        self.code(nr, format!("{wert:.4}"));
    }

    fn punkt(&mut self, ab: u16, (x, y): (f64, f64)) {
        self.zahl(ab, x);
        self.zahl(ab + 10, self.hoehe - y);
    }

    fn element(&mut self, art: &str, ebene: &str, f: Rgb) {
        self.code(0, art);
        self.code(8, ebene);
        self.code(62, farbe(f));
    }

    fn linienzug(&mut self, punkte: &[(f64, f64)], geschlossen: bool, f: Rgb) {
        self.element("POLYLINE", "LINIEN", f);
        self.code(66, 1);
        self.code(70, u8::from(geschlossen));
        for p in punkte {
            self.code(0, "VERTEX");
            self.code(8, "LINIEN");
            self.punkt(10, *p);
        }
        self.code(0, "SEQEND");
        self.code(8, "LINIEN");
    }

    /// Gefüllte konvexe Fläche aus Dreiecken.
    fn flaeche(&mut self, punkte: &[(f64, f64)], f: Rgb) {
        for i in 1..punkte.len().saturating_sub(1) {
            self.element("SOLID", "FLAECHEN", f);
            let ecken = [punkte[0], punkte[i], punkte[i + 1], punkte[i + 1]];
            for (k, p) in ecken.into_iter().enumerate() {
                self.punkt(10 + k as u16, p);
            }
        }
    }

    fn zeichnen(&mut self, e: &Element) {
        match e {
            Element::Linie {
                punkte,
                farbe: f,
                geschlossen,
                fuellung,
                ..
            } => {
                // Weiß heißt "Papier": keine Fläche nötig
                if let Some(fu) = fuellung.filter(|c| *c == *f) {
                    self.flaeche(punkte, fu);
                }
                self.linienzug(punkte, *geschlossen, *f);
            }
            Element::Kreis {
                mitte,
                radius,
                farbe: f,
                fuellung,
                ..
            } => {
                if f.is_none()
                    && let Some(fu) = fuellung
                {
                    let ecke = |i: i32| {
                        let w = f64::from(i) * std::f64::consts::TAU / 12.0;
                        (mitte.0 + radius * w.cos(), mitte.1 + radius * w.sin())
                    };
                    let punkte: Vec<_> = (0..12).map(ecke).collect();
                    self.flaeche(&punkte, *fu);
                }
                self.element("CIRCLE", "LINIEN", f.or(*fuellung).unwrap_or((0, 0, 0)));
                self.punkt(10, *mitte);
                self.zahl(40, *radius);
            }
            Element::Text {
                position,
                text,
                hoehe,
                farbe: f,
                waagerecht,
                senkrecht,
            } => {
                self.element("TEXT", "TEXT", *f);
                self.punkt(10, *position);
                // `hoehe` ist die Schriftgröße, DXF will die Höhe der Großbuchstaben
                self.zahl(40, hoehe * 0.7);
                self.code(1, dxf_text(text));
                self.code(
                    72,
                    match waagerecht {
                        Waagerecht::Links => 0,
                        Waagerecht::Mitte => 1,
                        Waagerecht::Rechts => 2,
                    },
                );
                self.code(
                    73,
                    match senkrecht {
                        Senkrecht::Unten => 1,
                        Senkrecht::Mitte => 2,
                        Senkrecht::Oben => 3,
                    },
                );
                self.punkt(11, *position);
            }
            Element::Bild {
                position: (x, y),
                breite: b,
                hoehe: h,
                ..
            } => {
                let ecken = [(*x, *y), (x + b, *y), (x + b, y + h), (*x, y + h)];
                self.linienzug(&ecken, true, (130, 130, 130));
            }
        }
    }
}

/// Ein Blatt als DXF-Datei. Zeichensatz ist wie bei R12 üblich ANSI_1252:
/// Dort sind Umlaute je ein Byte, gleich wie ihre Unicode-Nummer.
pub fn dxf_erzeugen(bild: &Blattbild) -> Vec<u8> {
    let text = dxf_text_erzeugen(bild);
    text.chars()
        .map(|c| u8::try_from(c as u32).unwrap_or(b'?'))
        .collect()
}

fn dxf_text_erzeugen(bild: &Blattbild) -> String {
    let mut s = Schreiber {
        t: String::new(),
        hoehe: bild.hoehe_mm,
    };
    s.code(0, "SECTION");
    s.code(2, "HEADER");
    s.code(9, "$ACADVER");
    s.code(1, "AC1009");
    s.code(9, "$DWGCODEPAGE");
    s.code(3, "ANSI_1252");
    s.code(9, "$EXTMIN");
    s.punkt(10, (0.0, bild.hoehe_mm));
    s.code(9, "$EXTMAX");
    s.punkt(10, (bild.breite_mm, 0.0));
    s.code(0, "ENDSEC");
    s.code(0, "SECTION");
    s.code(2, "TABLES");
    s.code(0, "TABLE");
    s.code(2, "LAYER");
    s.code(70, 3);
    for name in ["LINIEN", "TEXT", "FLAECHEN"] {
        s.code(0, "LAYER");
        s.code(2, name);
        s.code(70, 0);
        s.code(62, 7);
        s.code(6, "CONTINUOUS");
    }
    s.code(0, "ENDTAB");
    s.code(0, "ENDSEC");
    s.code(0, "SECTION");
    s.code(2, "ENTITIES");
    bild.elemente.iter().for_each(|e| s.zeichnen(e));
    s.code(0, "ENDSEC");
    s.code(0, "EOF");
    s.t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aufbau_und_umlaute() {
        let bild = Blattbild {
            name: "x".into(),
            breite_mm: 100.0,
            hoehe_mm: 50.0,
            elemente: vec![
                Element::Linie {
                    punkte: vec![(0.0, 0.0), (10.0, 0.0)],
                    breite: 0.3,
                    farbe: (20, 20, 20),
                    geschlossen: false,
                    fuellung: None,
                },
                Element::Text {
                    position: (5.0, 10.0),
                    text: "Schütz".into(),
                    hoehe: 3.5,
                    farbe: (20, 20, 20),
                    waagerecht: Waagerecht::Mitte,
                    senkrecht: Senkrecht::Mitte,
                },
            ],
        };
        let t = dxf_text_erzeugen(&bild);
        let zeilen: Vec<&str> = t.lines().collect();
        // Immer Paare: Code, Wert. Codes sind Zahlen.
        assert_eq!(zeilen.len() % 2, 0);
        assert!(zeilen.iter().step_by(2).all(|c| c.parse::<u16>().is_ok()));
        assert!(t.contains("Schütz"));
        assert!(dxf_erzeugen(&bild).windows(3).any(|b| b == b"h\xfct"));
        assert_eq!(dxf_text("5 Ω"), "5 \\U+03A9");
        assert!(t.contains("10\r\n5.0000\r\n20\r\n40.0000"), "y gespiegelt");
        assert!(t.ends_with("0\r\nEOF\r\n"));
        assert_eq!(farbe((20, 20, 20)), 7);
        assert_eq!(farbe((30, 90, 200)), 5);
    }
}
