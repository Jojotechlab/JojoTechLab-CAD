//! Eigene Schaltschrank-Symbole (Stil angelehnt an DIN EN 60617, eigene Zeichnung,
//! nichts aus anderen Programmen kopiert).
//!
//! Alle Symbole stehen senkrecht: Strom fließt von oben nach unten. Raster 2,5 mm.
//! Zweipole: Anschlüsse bei (0, -5) und (0, +5) mm. Dreipolige Geräte:
//! Pole bei x = -10, 0, +10 mm, Anschlüsse 1/3/5 oben und 2/4/6 unten.
//!
//! ```text
//!  Not-Halt     LS 1-polig    Motorschutz      Netzteil
//!     |            x            x  x  x       ┌─────────┐
//!  (──┤ /          \       [I>]─\──\──\       │ ~     / │
//!     |            |            |  |  |       │   /   = │
//! ```

use ecad_core::{Form, PinDef, Punkt, SymbolArt, SymbolDef};

fn pin(nummer: &str, x: i64, y: i64) -> PinDef {
    PinDef {
        nummer: nummer.into(),
        name: String::new(),
        position: Punkt::mm(x, y),
        ..Default::default()
    }
}

fn symbol(
    name: &str,
    kennbuchstabe: &str,
    art: SymbolArt,
    pins: Vec<PinDef>,
    grafik: Vec<Form>,
) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        kennbuchstabe: kennbuchstabe.into(),
        art,
        pins,
        grafik,
        quelle: None,
        verbunden: Vec::new(),
    }
}

fn zweipol(a: &str, b: &str) -> Vec<PinDef> {
    vec![pin(a, 0, -5), pin(b, 0, 5)]
}

/// Pins eines dreipoligen Geräts: 1/3/5 oben, 2/4/6 unten.
fn dreipol() -> Vec<PinDef> {
    vec![
        pin("1", -10, -5),
        pin("2", -10, 5),
        pin("3", 0, -5),
        pin("4", 0, 5),
        pin("5", 10, -5),
        pin("6", 10, 5),
    ]
}

/// Kreisbogen als Linienzug. Winkel in Grad, 0° = rechts, 90° = unten (y nach unten).
fn bogen(mitte: (f64, f64), r: f64, von: f64, bis: f64) -> Form {
    let punkte: Vec<(f64, f64)> = (0..=12)
        .map(|i| {
            let w = (von + (bis - von) * f64::from(i) / 12.0).to_radians();
            (mitte.0 + r * w.cos(), mitte.1 + r * w.sin())
        })
        .collect();
    Form::linie_mm(&punkte)
}

/// Schließer bei x: Zuleitung oben, Zunge von unten nach links oben.
fn schliesser_bei(x: f64) -> Vec<Form> {
    vec![
        Form::linie_mm(&[(x, -5.0), (x, -2.5)]),
        Form::linie_mm(&[(x, 5.0), (x, 2.5), (x - 2.5, -2.0)]),
    ]
}

/// Öffner bei x: Anschlag oben rechts, Zunge berührt den Anschlag.
/// (Anschlag bis x + 2,5 mm, nach Jojos Zeichnung.)
fn oeffner_bei(x: f64) -> Vec<Form> {
    vec![
        Form::linie_mm(&[(x, -5.0), (x, -2.5), (x + 2.5, -2.5)]),
        Form::linie_mm(&[(x, 5.0), (x, 2.5), (x + 2.5, -3.0)]),
    ]
}

/// Kleines Kreuz am festen Kontakt: Leistungsschalter-Funktion.
fn kreuz_bei(x: f64) -> Vec<Form> {
    let d = 0.9;
    vec![
        Form::linie_mm(&[(x - d, -2.5 - d), (x + d, -2.5 + d)]),
        Form::linie_mm(&[(x - d, -2.5 + d), (x + d, -2.5 - d)]),
    ]
}

/// Kleiner Kreis am festen Kontakt: Lasttrennschalter.
fn trenner_bei(x: f64) -> Vec<Form> {
    vec![Form::kreis_mm((x, -2.5), 0.6)]
}

/// Drei Pole mit gemeinsamer Wirklinie (gestrichelt gedacht) nach links bis `bis_x`.
fn drei_pole(pol: fn(f64) -> Vec<Form>, extra: fn(f64) -> Vec<Form>, bis_x: f64) -> Vec<Form> {
    let mut g = Vec::new();
    for x in [-10.0, 0.0, 10.0] {
        g.extend(pol(x));
        g.extend(extra(x));
    }
    g.push(Form::linie_mm(&[(bis_x, 0.0), (8.75, 0.0)]));
    g
}

/// Thermischer Auslöser (Bimetall-Haken) als Kästchen links bei x.
fn thermisch_bei(x: f64) -> Vec<Form> {
    vec![
        Form::rechteck_mm((x - 3.0, -1.5), (x, 1.5)),
        Form::linie_mm(&[
            (x - 2.5, 0.75),
            (x - 2.0, 0.75),
            (x - 2.0, -0.75),
            (x - 1.0, -0.75),
            (x - 1.0, 0.75),
            (x - 0.5, 0.75),
        ]),
    ]
}

/// Magnetischer Auslöser "I>" als Kästchen links bei x.
fn magnetisch_bei(x: f64) -> Vec<Form> {
    vec![
        Form::rechteck_mm((x - 3.0, -1.5), (x, 1.5)),
        Form::text_mm((x - 1.5, 0.0), "I>", 1.5),
    ]
}

/// Alle Schaltschrank-Symbole (zusätzlich zu den Grundsymbolen aus ecad-lib).
pub fn schranksymbole() -> Vec<SymbolDef> {
    let mut v = vec![
        // ── Steuerung ───────────────────────────────────────────────
        symbol(
            "taster_oeffner",
            "S",
            SymbolArt::Oeffner,
            zweipol("11", "12"),
            {
                // Nach Jojos Zeichnung: kurzer Betätiger, Wirklinie gestrichelt
                let mut g = oeffner_bei(0.0);
                g.push(Form::linie_mm(&[(-2.5, -1.25), (-2.5, 1.25)]));
                for x0 in [-2.5, -1.5, -0.5, 0.5] {
                    g.push(Form::linie_mm(&[(x0, 0.0), (x0 + 0.5, 0.0)]));
                }
                g
            },
        ),
        symbol("not_halt", "S", SymbolArt::Oeffner, zweipol("11", "12"), {
            // Öffner mit Pilzkopf (Halbkreis) und Verrastung
            let mut g = oeffner_bei(0.0);
            g.push(Form::linie_mm(&[(1.1, 0.0), (-5.0, 0.0)]));
            g.push(Form::linie_mm(&[(-5.0, -2.5), (-5.0, 2.5)]));
            g.push(bogen((-5.0, 0.0), 2.5, 90.0, 270.0));
            g.push(Form::linie_mm(&[(-3.0, 0.0), (-2.5, -1.0), (-2.0, 0.0)]));
            g
        }),
        symbol(
            "endschalter",
            "B",
            SymbolArt::Schliesser,
            zweipol("13", "14"),
            {
                // Schließer mit Rollen-/Nocken-Betätiger (Dreieck)
                let mut g = schliesser_bei(0.0);
                g.push(Form::linie_mm(&[(-1.25, 0.0), (-3.75, 0.0)]));
                g.push(Form::linie_mm(&[
                    (-3.75, 0.0),
                    (-5.25, -1.5),
                    (-5.25, 1.5),
                    (-3.75, 0.0),
                ]));
                g
            },
        ),
        symbol("zeitrelais", "K", SymbolArt::Spule, zweipol("A1", "A2"), {
            // Spule mit Zusatzfeld (Kreuz) = anzugverzögert
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, -2.0)]),
                Form::rechteck_mm((-3.75, -2.0), (3.75, 2.0)),
                Form::rechteck_mm((-7.5, -2.0), (-3.75, 2.0)),
                Form::linie_mm(&[(-7.5, -2.0), (-3.75, 2.0)]),
                Form::linie_mm(&[(-7.5, 2.0), (-3.75, -2.0)]),
                Form::linie_mm(&[(0.0, 2.0), (0.0, 5.0)]),
            ]
        }),
        symbol(
            "ueberlast_oeffner",
            "F",
            SymbolArt::Oeffner,
            zweipol("95", "96"),
            {
                // Hilfskontakt des Überlastrelais: Öffner mit thermischem Betätiger
                let mut g = oeffner_bei(0.0);
                g.push(Form::linie_mm(&[(1.1, 0.0), (-4.0, 0.0)]));
                g.push(Form::linie_mm(&[
                    (-4.0, 0.0),
                    (-4.0, -1.25),
                    (-5.5, -1.25),
                    (-5.5, 1.25),
                    (-4.0, 1.25),
                ]));
                g
            },
        ),
        symbol("hupe", "P", SymbolArt::Allgemein, zweipol("X1", "X2"), {
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, -1.25)]),
                bogen((0.0, 1.25), 2.5, 180.0, 360.0),
                Form::linie_mm(&[(-2.5, 1.25), (2.5, 1.25)]),
                Form::linie_mm(&[(0.0, 1.25), (0.0, 5.0)]),
            ]
        }),
        symbol(
            "netzteil",
            "G",
            SymbolArt::Allgemein,
            vec![
                pin("L", -5, -10),
                pin("N", 0, -10),
                pin("PE", 5, -10),
                pin("+", -5, 10),
                pin("-", 5, 10),
            ],
            vec![
                Form::rechteck_mm((-7.5, -5.0), (7.5, 5.0)),
                Form::linie_mm(&[(-7.5, 5.0), (7.5, -5.0)]),
                Form::linie_mm(&[(-5.0, -10.0), (-5.0, -5.0)]),
                Form::linie_mm(&[(0.0, -10.0), (0.0, -5.0)]),
                Form::linie_mm(&[(5.0, -10.0), (5.0, -5.0)]),
                Form::linie_mm(&[(-5.0, 10.0), (-5.0, 5.0)]),
                Form::linie_mm(&[(5.0, 10.0), (5.0, 5.0)]),
                Form::text_mm((-4.0, -2.5), "~", 2.5),
                Form::text_mm((4.0, 2.5), "=", 2.5),
            ],
        ),
        symbol(
            "trafo",
            "T",
            SymbolArt::Allgemein,
            vec![
                pin("1", -5, -10),
                pin("2", 5, -10),
                pin("3", -5, 10),
                pin("4", 5, 10),
            ],
            vec![
                Form::kreis_mm((0.0, -2.5), 3.5),
                Form::kreis_mm((0.0, 2.5), 3.5),
                Form::linie_mm(&[(-5.0, -10.0), (-5.0, -7.5), (-2.0, -5.3)]),
                Form::linie_mm(&[(5.0, -10.0), (5.0, -7.5), (2.0, -5.3)]),
                Form::linie_mm(&[(-5.0, 10.0), (-5.0, 7.5), (-2.0, 5.3)]),
                Form::linie_mm(&[(5.0, 10.0), (5.0, 7.5), (2.0, 5.3)]),
            ],
        ),
        // ── Hauptstrom ──────────────────────────────────────────────
        symbol("ls_1polig", "F", SymbolArt::Allgemein, zweipol("1", "2"), {
            // Leitungsschutzschalter nach Jojos Zeichnung:
            // Zunge, Auslöser-Zickzack mit Pfeil, Kreuz am festen Kontakt
            vec![
                Form::linie_mm(&[(0.0, 2.5), (0.0, 5.0)]),
                Form::linie_mm(&[(0.0, -2.5), (0.0, -5.0)]),
                Form::linie_mm(&[(0.0, 2.5), (-2.5, -2.5)]),
                Form::linie_mm(&[
                    (-1.5, -0.5),
                    (-2.5, 0.5),
                    (-3.5, -0.5),
                    (-4.5, 0.5),
                    (-3.5, 1.5),
                    (-4.5, 2.5),
                ]),
                // Pfeil klein und hoch genug, damit die Nummer 2 lesbar bleibt
                Form::linie_mm(&[(-1.0, 0.5), (-1.5, 1.0)]),
                Form::flaeche_mm(&[(-1.8, 0.7), (-1.2, 1.3), (-2.1, 1.6)]),
                Form::linie_mm(&[(-0.5, -3.0), (0.5, -4.0)]),
                Form::linie_mm(&[(0.5, -3.0), (-0.5, -4.0)]),
                Form::linie_mm(&[(-0.5, -2.5), (0.5, -2.5)]),
            ]
        }),
        symbol("ls_3polig", "F", SymbolArt::Allgemein, dreipol(), {
            let mut g = drei_pole(schliesser_bei, kreuz_bei, -13.5);
            g.extend(magnetisch_bei(-13.5));
            g
        }),
        symbol("motorschutz", "Q", SymbolArt::Allgemein, dreipol(), {
            // Motorschutzschalter: Leistungsschalter + thermischer und magnetischer Auslöser
            let mut g = drei_pole(schliesser_bei, kreuz_bei, -13.5);
            g.extend(magnetisch_bei(-13.5));
            g.extend(thermisch_bei(-16.5));
            g
        }),
        symbol("hauptschalter", "Q", SymbolArt::Allgemein, dreipol(), {
            // Lasttrennschalter mit Drehantrieb
            let mut g = drei_pole(schliesser_bei, trenner_bei, -15.0);
            g.push(Form::linie_mm(&[
                (-15.0, -1.25),
                (-16.25, -1.25),
                (-16.25, 1.25),
                (-17.5, 1.25),
            ]));
            g
        }),
        symbol("ueberlastrelais", "F", SymbolArt::Allgemein, dreipol(), {
            // Thermisches Überlastrelais: Bimetall-Haken in jedem Pol, gemeinsamer Kasten
            let mut g = Vec::new();
            for x in [-10.0, 0.0, 10.0] {
                g.push(Form::linie_mm(&[
                    (x, -5.0),
                    (x, -1.25),
                    (x + 1.25, -1.25),
                    (x + 1.25, 1.25),
                    (x, 1.25),
                    (x, 5.0),
                ]));
            }
            g.push(Form::rechteck_mm((-12.5, -2.5), (12.5, 2.5)));
            g
        }),
        // ── Unterbrechungspunkt ─────────────────────────────────────
        // Leitung endet in einem Pfeil; Name = Kennzeichen (z. B. "U1"),
        // der Querverweis zeigt, wo es weitergeht.
        symbol(
            "unterbrechung",
            "",
            SymbolArt::Unterbrechung,
            vec![PinDef {
                nummer_aus: true,
                ..pin("1", 0, -5)
            }],
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, -2.5)]),
                Form::Flaeche {
                    punkte: vec![Punkt::mm(-2, -2), Punkt::mm(2, -2), Punkt::mm(0, 1)],
                },
            ],
        ),
    ];
    v.push(motor_6());
    v.extend(crate::sps::symbole());
    v
}

/// Drehstrommotor mit sechs Klemmen. Unten W2/U2/V2 wie auf dem Klemmbrett:
/// senkrechte Verbindungen ergeben Dreieck, unten gebrückt ist Stern.
fn motor_6() -> SymbolDef {
    let mut g = vec![Form::kreis_mm((0.0, 0.0), 6.0)];
    for (x, innen) in [(-10.0, -4.0), (0.0, 0.0), (10.0, 4.0)] {
        let y = if innen == 0.0 { 6.0 } else { 4.5 };
        for seite in [-1.0, 1.0] {
            g.push(Form::linie_mm(&[
                (x, 10.0 * seite),
                (x, 7.5 * seite),
                (innen, y * seite),
            ]));
        }
    }
    g.push(Form::linie_mm(&[(6.0, 0.0), (15.0, 0.0)]));
    let text = |t: &str, y| Form::Text {
        position: Punkt::mm_f(0.0, y),
        text: t.into(),
        hoehe: ecad_core::Laenge::mm_f(3.0),
    };
    g.push(text("M", -1.5));
    g.push(text("3~", 2.0));
    let pins = vec![
        pin("U1", -10, -10),
        pin("V1", 0, -10),
        pin("W1", 10, -10),
        pin("W2", -10, 10),
        pin("U2", 0, 10),
        pin("V2", 10, 10),
        pin("PE", 15, 0),
    ];
    symbol("motor_6", "M", SymbolArt::Allgemein, pins, g)
}

/// Symbol-Leisten im Reiter Schaltschrank: (Symbolname, Anzeige).
/// Enthält auch Grundsymbole aus ecad-lib (Schließer, Spule, Motor …).
pub const STEUERUNG: [(&str, &str); 16] = [
    ("schliesser", "Schließer"),
    ("oeffner", "Öffner"),
    ("taster", "Taster (Ein)"),
    ("taster_oeffner", "Taster (Aus)"),
    ("not_halt", "Not-Halt"),
    ("endschalter", "Endschalter"),
    ("spule", "Schützspule"),
    ("zeitrelais", "Zeitrelais"),
    ("ueberlast_oeffner", "Überlast-Kontakt 95/96"),
    ("meldeleuchte", "Meldeleuchte"),
    ("hupe", "Hupe"),
    ("netzteil", "Netzteil 24 V"),
    ("sps_ein8", "SPS: 8 digitale Eingänge"),
    ("sps_aus8", "SPS: 8 digitale Ausgänge"),
    ("kleinsteuerung", "Kleinsteuerung 8E/4A"),
    ("unterbrechung", "Unterbrechung"),
];

/// Leiste "Hauptstrom".
pub const HAUPTSTROM: [(&str, &str); 12] = [
    ("hauptschalter", "Hauptschalter"),
    ("ls_1polig", "LS 1-polig"),
    ("ls_3polig", "LS 3-polig"),
    ("sicherung", "Sicherung"),
    ("motorschutz", "Motorschutzschalter"),
    ("hauptkontakte", "Schütz Hauptkontakte"),
    ("ueberlastrelais", "Überlastrelais"),
    ("motor", "Motor 3~"),
    ("motor_6", "Motor 3~, 6 Klemmen (Stern-Dreieck)"),
    ("trafo", "Steuertrafo"),
    ("klemme", "Klemme"),
    ("unterbrechung", "Unterbrechung"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_auf_raster_und_an_einer_linie() {
        let raster = ecad_core::Laenge::mm_f(2.5);
        for s in schranksymbole() {
            assert!(!s.grafik.is_empty(), "{} hat keine Grafik", s.name);
            for p in &s.pins {
                assert_eq!(
                    p.position.auf_raster(raster),
                    p.position,
                    "{}:{}",
                    s.name,
                    p.nummer
                );
                let beruehrt = s.grafik.iter().any(|f| match f {
                    Form::Linie { punkte } => {
                        punkte.first() == Some(&p.position) || punkte.last() == Some(&p.position)
                    }
                    _ => false,
                });
                assert!(beruehrt, "{}:{} hat keine Anschlusslinie", s.name, p.nummer);
            }
        }
    }

    #[test]
    fn namen_eindeutig_und_ohne_konflikt() {
        let mut alle: Vec<String> = ecad_lib::grundsymbole()
            .into_iter()
            .map(|s| s.name)
            .collect();
        alle.extend(
            modul_haus::installationssymbole()
                .into_iter()
                .map(|s| s.name),
        );
        alle.extend(
            modul_haus::bastel::bastelsymbole()
                .into_iter()
                .map(|s| s.name),
        );
        for s in schranksymbole() {
            assert!(!alle.contains(&s.name), "{} gibt es schon", s.name);
            alle.push(s.name);
        }
    }

    #[test]
    fn leisten_zeigen_nur_bekannte_symbole() {
        let mut namen: Vec<String> = ecad_lib::grundsymbole()
            .into_iter()
            .map(|s| s.name)
            .collect();
        namen.extend(schranksymbole().into_iter().map(|s| s.name));
        for (n, _) in STEUERUNG.iter().chain(&HAUPTSTROM) {
            assert!(namen.iter().any(|x| x == n), "{n} fehlt");
        }
        // Jedes neue Symbol steht in einer Leiste
        for s in schranksymbole() {
            assert!(
                STEUERUNG
                    .iter()
                    .chain(&HAUPTSTROM)
                    .any(|(n, _)| *n == s.name),
                "{} fehlt in den Leisten",
                s.name
            );
        }
    }

    #[test]
    fn kennbuchstaben_sind_hauptklassen() {
        // Unterbrechungspunkte haben einen Namen statt Kennbuchstaben
        for s in schranksymbole()
            .into_iter()
            .filter(|s| s.art != SymbolArt::Unterbrechung)
        {
            let c = s.kennbuchstabe.chars().next().unwrap();
            assert!(crate::bmk::kennbuchstabe(c).is_some(), "{}", s.name);
        }
    }

    #[test]
    fn kontakte_haben_pinpaare() {
        for s in schranksymbole().iter().filter(|s| s.art.ist_kontakt()) {
            assert_eq!(s.pins.len() % 2, 0, "{}", s.name);
        }
    }
}
