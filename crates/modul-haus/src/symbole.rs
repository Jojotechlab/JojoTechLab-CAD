//! Eigene Installations-Symbole für den Grundriss (Stil angelehnt an
//! DIN EN 60617-11, eigene Zeichnung, nichts kopiert). Dieselben Geräte mit allen
//! Anschlüssen stehen in `stromlaufplan`.
//!
//! Einpolige Darstellung: Ein Anschluss "1" oben bei (0, -5) mm steht für die
//! ganze Leitung (z. B. NYM-J 3×1,5). Abzweigdose und Verteiler haben mehrere.
//!
//! ```text
//!  Steckdose  Schalter   Leuchte   Abzweigdose
//!     |          |  /       |          |
//!   ──┴──        o         \|/      ── o ──
//!    \_/                   /|\         |
//! ```

use ecad_core::{Form, PinDef, Punkt, SymbolArt, SymbolDef};

pub(crate) fn pin(nummer: &str, x: i64, y: i64) -> PinDef {
    PinDef {
        nummer: nummer.into(),
        name: String::new(),
        position: Punkt::mm(x, y),
        ..Default::default()
    }
}

pub(crate) fn symbol(
    name: &str,
    kennbuchstabe: &str,
    pins: Vec<PinDef>,
    grafik: Vec<Form>,
) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        kennbuchstabe: kennbuchstabe.into(),
        art: SymbolArt::Allgemein,
        pins,
        grafik,
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

/// Kleine Hilfe: Pins im Symbol fest verbinden.
trait MitVerbindung {
    fn mit_verbindung(self, pins: &[&str]) -> Self;
}

impl MitVerbindung for SymbolDef {
    fn mit_verbindung(mut self, pins: &[&str]) -> SymbolDef {
        self.verbunden
            .push(pins.iter().map(|p| p.to_string()).collect());
        self
    }
}

/// Kreisbogen als Linienzug. Winkel in Grad, 0° = rechts, 90° = unten (y nach unten).
pub(crate) fn bogen(mitte: (f64, f64), r: f64, von: f64, bis: f64) -> Form {
    let schritte = 12;
    let punkte: Vec<(f64, f64)> = (0..=schritte)
        .map(|i| {
            let w = (von + (bis - von) * i as f64 / schritte as f64).to_radians();
            (mitte.0 + r * w.cos(), mitte.1 + r * w.sin())
        })
        .collect();
    Form::linie_mm(&punkte)
}

/// Zuleitung von oben (Anschluss bei y = -5) bis `bis_y`.
fn zuleitung(bis_y: f64) -> Form {
    Form::linie_mm(&[(0.0, -5.0), (0.0, bis_y)])
}

/// Steckdose (Schutzkontakt): Halbkreis mit dem Bogen zum Anschluss,
/// gerade Seite unten (zur Wand), Querstrich oben am Bogen = Schutzkontakt.
fn steckdose_grafik() -> Vec<Form> {
    vec![
        zuleitung(-2.5),
        // Bogen von links über oben nach rechts (Mitte unten bei y = 0)
        bogen((0.0, 0.0), 2.5, 180.0, 360.0),
        Form::linie_mm(&[(-2.5, 0.0), (2.5, 0.0)]),
        // Schutzkontakt: waagerechter Strich am Scheitel
        Form::linie_mm(&[(-2.0, -2.5), (2.0, -2.5)]),
    ]
}

/// Schalter-Hebel: Linie aus dem Kreis schräg nach oben rechts (`richtung` = +1)
/// oder unten links (-1), am Ende `haken` kurze Querstriche.
fn hebel(richtung: f64, haken: usize) -> Vec<Form> {
    let r = richtung;
    let mut g = vec![Form::linie_mm(&[(0.9 * r, -0.9 * r), (4.0 * r, -4.0 * r)])];
    for h in 0..haken {
        // Haken sitzen am Ende des Hebels, quer dazu
        let t = 4.0 - h as f64 * 1.0;
        g.push(Form::linie_mm(&[
            (t * r, -t * r),
            ((t + 0.9) * r, (-t + 0.9) * r),
        ]));
    }
    g
}

/// Werkzeug-Leiste im Reiter Haus: (Symbolname, Anzeigename).
pub const PALETTE: [(&str, &str); 15] = [
    ("steckdose", "Steckdose"),
    ("steckdose_2fach", "Steckdose 2-fach"),
    ("ausschalter", "Ausschalter"),
    ("serienschalter", "Serienschalter"),
    ("wechselschalter", "Wechselschalter"),
    ("kreuzschalter", "Kreuzschalter"),
    ("taster_haus", "Taster"),
    ("bewegungsmelder", "Bewegungsmelder"),
    ("leuchte", "Leuchte"),
    ("abzweigdose", "Abzweigdose"),
    ("verteiler", "Verteiler"),
    ("herd", "Herd"),
    ("durchlauferhitzer", "Durchlauferhitzer"),
    ("klingel", "Klingel"),
    ("rauchmelder", "Rauchmelder"),
];

/// Alle Installations-Symbole des Moduls Haus, alle einpolig (Grundriss).
pub fn installationssymbole() -> Vec<SymbolDef> {
    let mut symbole = zeichnen();
    symbole.iter_mut().for_each(|s| s.einpolig = true);
    symbole
}

fn zeichnen() -> Vec<SymbolDef> {
    let oben = || vec![pin("1", 0, -5)];
    let schalter = |hebel_liste: Vec<Vec<Form>>| {
        let mut g = vec![zuleitung(-1.25), Form::kreis_mm((0.0, 0.0), 1.25)];
        for h in hebel_liste {
            g.extend(h);
        }
        g
    };
    let d = 2.5 * std::f64::consts::FRAC_1_SQRT_2;
    vec![
        symbol("steckdose", "X", oben(), steckdose_grafik()),
        symbol("steckdose_2fach", "X", oben(), {
            let mut g = steckdose_grafik();
            // Mehrfach-Steckdose: Anzahl neben dem Symbol
            g.push(Form::text_mm((4.0, -1.25), "2", 2.5));
            g
        }),
        // Ausschalter: ein Haken
        symbol("ausschalter", "S", oben(), schalter(vec![hebel(1.0, 1)])),
        // Serienschalter: zwei Haken am selben Hebel
        symbol("serienschalter", "S", oben(), schalter(vec![hebel(1.0, 2)])),
        // Wechselschalter: Hebel nach beiden Seiten, je ein Haken
        symbol(
            "wechselschalter",
            "S",
            oben(),
            schalter(vec![hebel(1.0, 1), hebel(-1.0, 1)]),
        ),
        // Kreuzschalter: wie Wechselschalter plus zweite Diagonale
        symbol(
            "kreuzschalter",
            "S",
            oben(),
            schalter(vec![
                hebel(1.0, 1),
                hebel(-1.0, 1),
                vec![
                    Form::linie_mm(&[(-0.9, -0.9), (-3.25, -3.25)]),
                    Form::linie_mm(&[(0.9, 0.9), (3.25, 3.25)]),
                ],
            ]),
        ),
        // Taster: Kreis mit Punkt in der Mitte
        symbol(
            "taster_haus",
            "S",
            oben(),
            vec![
                zuleitung(-1.25),
                Form::kreis_mm((0.0, 0.0), 1.25),
                Form::kreis_mm((0.0, 0.0), 0.35),
            ],
        ),
        // Bewegungsmelder: Kasten mit "PIR", darunter der Bereich, den er sieht
        symbol(
            "bewegungsmelder",
            "B",
            oben(),
            vec![
                zuleitung(-2.5),
                Form::rechteck_mm((-3.0, -2.5), (3.0, 1.0)),
                Form::text_mm((0.0, -0.75), "PIR", 2.5),
                bogen((0.0, 1.0), 1.5, 25.0, 155.0),
                bogen((0.0, 1.0), 2.75, 25.0, 155.0),
            ],
        ),
        // Leuchte: Kreuz, Zuleitung bis zur Mitte
        symbol(
            "leuchte",
            "E",
            oben(),
            vec![
                zuleitung(0.0),
                Form::linie_mm(&[(-d, -d), (d, d)]),
                Form::linie_mm(&[(-d, d), (d, -d)]),
            ],
        ),
        symbol(
            "abzweigdose",
            "X",
            vec![
                pin("1", 0, -5),
                pin("2", 5, 0),
                pin("3", 0, 5),
                pin("4", -5, 0),
            ],
            vec![
                zuleitung(-1.25),
                Form::linie_mm(&[(1.25, 0.0), (5.0, 0.0)]),
                Form::linie_mm(&[(0.0, 1.25), (0.0, 5.0)]),
                Form::linie_mm(&[(-1.25, 0.0), (-5.0, 0.0)]),
                Form::kreis_mm((0.0, 0.0), 1.25),
                Form::kreis_mm((0.0, 0.0), 0.4),
            ],
        )
        .mit_verbindung(&["1", "2", "3", "4"]),
        symbol(
            "verteiler",
            "UV",
            vec![pin("1", -5, 5), pin("2", 0, 5), pin("3", 5, 5)],
            vec![
                Form::rechteck_mm((-7.5, -2.5), (7.5, 2.5)),
                Form::text_mm((0.0, 0.0), "UV", 2.5),
                // Abgänge nach unten
                Form::linie_mm(&[(-5.0, 2.5), (-5.0, 5.0)]),
                Form::linie_mm(&[(0.0, 2.5), (0.0, 5.0)]),
                Form::linie_mm(&[(5.0, 2.5), (5.0, 5.0)]),
            ],
        ),
        // Herd: Rechteck mit Kochstellen
        symbol(
            "herd",
            "E",
            oben(),
            vec![
                zuleitung(-2.5),
                Form::rechteck_mm((-3.75, -2.5), (3.75, 2.5)),
                Form::kreis_mm((-1.75, 0.0), 1.0),
                Form::kreis_mm((1.75, 0.0), 1.0),
            ],
        ),
        symbol(
            "durchlauferhitzer",
            "E",
            oben(),
            vec![
                zuleitung(-2.5),
                Form::rechteck_mm((-3.75, -2.5), (3.75, 2.5)),
                Form::text_mm((0.0, 0.0), "DLE", 2.0),
            ],
        ),
        // Klingel oder Gong: Glocke mit Klöppel
        symbol(
            "klingel",
            "P",
            oben(),
            vec![
                zuleitung(-1.5),
                bogen((0.0, 1.0), 2.5, 180.0, 360.0),
                Form::linie_mm(&[(-2.5, 1.0), (2.5, 1.0)]),
                Form::scheibe_mm((0.0, 1.8), 0.6),
            ],
        ),
        // Rauchmelder: meist mit Batterie, darum darf der Anschluss offen bleiben
        symbol(
            "rauchmelder",
            "B",
            vec![PinDef {
                darf_offen: true,
                ..pin("1", 0, -5)
            }],
            vec![
                zuleitung(-3.0),
                Form::kreis_mm((0.0, 0.0), 3.0),
                Form::text_mm((0.0, 0.0), "RM", 2.5),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_eindeutig_und_pins_im_raster() {
        let s = installationssymbole();
        assert_eq!(s.len(), 15);
        let mut namen: Vec<&str> = s.iter().map(|x| x.name.as_str()).collect();
        namen.sort();
        namen.dedup();
        assert_eq!(namen.len(), 15);
        let raster = ecad_core::Laenge::mm_f(2.5).0;
        for sym in &s {
            assert!(!sym.pins.is_empty(), "{}", sym.name);
            for p in &sym.pins {
                assert_eq!(p.position.x.0 % raster, 0, "{} Pin {}", sym.name, p.nummer);
                assert_eq!(p.position.y.0 % raster, 0, "{} Pin {}", sym.name, p.nummer);
            }
        }
    }

    #[test]
    fn alte_plaene_werden_als_einpolig_erkannt() {
        // Der Kern führt eine eigene Namensliste: Sie muss zu dieser hier passen
        let spaeter = ["bewegungsmelder", "klingel", "rauchmelder"];
        for s in installationssymbole() {
            assert!(s.einpolig, "{}", s.name);
            // Diese kamen später dazu, in alten Plänen heißen höchstens eigene Symbole so
            if spaeter.contains(&s.name.as_str()) {
                continue;
            }
            let mut alt = ecad_core::SymbolDef {
                einpolig: false,
                ..s
            };
            alt.einpolig_nachtragen();
            assert!(alt.einpolig, "{} fehlt in ansichten.rs", alt.name);
        }
    }

    #[test]
    fn palette_passt_zu_den_symbolen() {
        let namen: Vec<String> = installationssymbole().into_iter().map(|s| s.name).collect();
        let palette: Vec<String> = PALETTE.iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(namen, palette);
    }

    #[test]
    fn keine_namensgleichheit_mit_grundsymbolen() {
        let grund: Vec<String> = ecad_lib::grundsymbole()
            .into_iter()
            .map(|s| s.name)
            .collect();
        for s in installationssymbole() {
            assert!(!grund.contains(&s.name), "{} gibt es schon", s.name);
        }
    }
}
