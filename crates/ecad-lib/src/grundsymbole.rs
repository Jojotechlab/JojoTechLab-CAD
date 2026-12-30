//! Eigene Grundsymbole (Stil angelehnt an DIN EN 60617, eigene Zeichnung).
//!
//! Alle Symbole stehen senkrecht: Strom fließt von oben nach unten.
//! Raster 2,5 mm. Zweipole haben ihre Anschlüsse bei (0, -5) und (0, +5) mm.
//!
//! ```text
//!  Schließer   Öffner    Wechsler    Spule     Lampe    Klemme
//!     |          |__      |  |         |         |        |
//!      \        /         └\        ┌──┴──┐     (X)       o
//!     |         |            |      └──┬──┘      |        |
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
        einpolig: false,
    }
}

/// Schließer-Kontakt bei x: Zuleitungen oben/unten, Kontaktzunge nach links.
pub(crate) fn schliesser_bei(x: f64) -> Vec<Form> {
    vec![
        Form::linie_mm(&[(x, -5.0), (x, -2.5)]),
        Form::linie_mm(&[(x, 5.0), (x, 2.5), (x - 2.5, -2.0)]),
    ]
}

/// Öffner-Kontakt bei x: Anschlag oben rechts, Zunge berührt den Anschlag.
/// (Anschlag bis x + 2,5 mm, nach Jojos Zeichnung.)
fn oeffner_bei(x: f64) -> Vec<Form> {
    vec![
        Form::linie_mm(&[(x, -5.0), (x, -2.5), (x + 2.5, -2.5)]),
        Form::linie_mm(&[(x, 5.0), (x, 2.5), (x + 2.5, -3.0)]),
    ]
}

/// Alle eingebauten Symbole.
pub fn grundsymbole() -> Vec<SymbolDef> {
    let zweipol = |a: &str, b: &str| vec![pin(a, 0, -5), pin(b, 0, 5)];
    // Diagonale eines Kreises mit Radius r (für das Kreuz der Lampe)
    let d = 2.5 * std::f64::consts::FRAC_1_SQRT_2;
    let mut alle = vec![
        symbol(
            "schliesser",
            "S",
            SymbolArt::Schliesser,
            zweipol("13", "14"),
            schliesser_bei(0.0),
        ),
        symbol(
            "oeffner",
            "S",
            SymbolArt::Oeffner,
            zweipol("21", "22"),
            oeffner_bei(0.0),
        ),
        // Umschalt-Kontakt eines Relais: 11 ist der gemeinsame Anschluss, in Ruhe
        // verbunden mit 12 (Öffner), betätigt mit 14 (Schließer)
        symbol(
            "wechsler",
            "K",
            SymbolArt::Wechsler,
            // Reihenfolge wichtig: gemeinsamer Anschluss, Öffner, Schließer
            vec![pin("11", 0, 5), pin("12", -5, -5), pin("14", 0, -5)],
            {
                let mut g = schliesser_bei(0.0);
                // Anschlag des Öffners: endet an der Zunge
                g.push(Form::linie_mm(&[(-5.0, -5.0), (-5.0, -1.5), (-2.22, -1.5)]));
                g
            },
        ),
        symbol("taster", "S", SymbolArt::Schliesser, zweipol("13", "14"), {
            // Schließer mit Betätiger (Druckknopf) links
            let mut g = schliesser_bei(0.0);
            g.push(Form::linie_mm(&[(-1.25, 0.0), (-5.0, 0.0)]));
            g.push(Form::linie_mm(&[(-5.0, -1.25), (-5.0, 1.25)]));
            g
        }),
        symbol(
            "spule",
            "K",
            SymbolArt::Spule,
            zweipol("A1", "A2"),
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, -2.0)]),
                Form::rechteck_mm((-3.75, -2.0), (3.75, 2.0)),
                Form::linie_mm(&[(0.0, 2.0), (0.0, 5.0)]),
            ],
        ),
        symbol(
            "hauptkontakte",
            "Q",
            SymbolArt::Schliesser,
            vec![
                pin("1", -10, -5),
                pin("2", -10, 5),
                pin("3", 0, -5),
                pin("4", 0, 5),
                pin("5", 10, -5),
                pin("6", 10, 5),
            ],
            {
                let mut g = schliesser_bei(-10.0);
                g.extend(schliesser_bei(0.0));
                g.extend(schliesser_bei(10.0));
                // Mechanische Verbindung der drei Zungen
                g.push(Form::linie_mm(&[(-11.25, 0.0), (8.75, 0.0)]));
                g
            },
        ),
        symbol(
            "lampe",
            "E",
            SymbolArt::Allgemein,
            zweipol("X1", "X2"),
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, -2.5)]),
                Form::kreis_mm((0.0, 0.0), 2.5),
                Form::linie_mm(&[(-d, -d), (d, d)]),
                Form::linie_mm(&[(-d, d), (d, -d)]),
                Form::linie_mm(&[(0.0, 2.5), (0.0, 5.0)]),
            ],
        ),
        symbol(
            "klemme",
            "X",
            SymbolArt::Klemme,
            zweipol("1", "2"),
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, -1.0)]),
                Form::kreis_mm((0.0, 0.0), 1.0),
                Form::linie_mm(&[(0.0, 1.0), (0.0, 5.0)]),
            ],
        ),
        symbol(
            "sicherung",
            "F",
            SymbolArt::Allgemein,
            zweipol("1", "2"),
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, 5.0)]),
                Form::rechteck_mm((-1.25, -3.5), (1.25, 3.5)),
            ],
        ),
        symbol(
            "motor",
            "M",
            SymbolArt::Allgemein,
            vec![
                pin("U1", -10, -10),
                pin("V1", 0, -10),
                pin("W1", 10, -10),
                pin("PE", 0, 10),
            ],
            vec![
                Form::kreis_mm((0.0, 0.0), 6.0),
                Form::linie_mm(&[(-10.0, -10.0), (-10.0, -7.5), (-4.0, -4.5)]),
                Form::linie_mm(&[(0.0, -10.0), (0.0, -6.0)]),
                Form::linie_mm(&[(10.0, -10.0), (10.0, -7.5), (4.0, -4.5)]),
                Form::linie_mm(&[(0.0, 6.0), (0.0, 10.0)]),
                Form::text_mm((0.0, -1.0), "M", 3.5),
                Form::text_mm((0.0, 2.75), "3~", 2.5),
            ],
        ),
        symbol(
            "meldeleuchte",
            "P",
            SymbolArt::Allgemein,
            zweipol("X1", "X2"),
            vec![
                Form::linie_mm(&[(0.0, -5.0), (0.0, -2.5)]),
                Form::kreis_mm((0.0, 0.0), 2.5),
                Form::linie_mm(&[(-d, -d), (d, d)]),
                Form::linie_mm(&[(-d, d), (d, -d)]),
                Form::linie_mm(&[(0.0, 2.5), (0.0, 5.0)]),
                // Strahlen: Leuchtmelder
                Form::linie_mm(&[(2.5, -2.5), (4.0, -4.0)]),
                Form::linie_mm(&[(3.0, -1.0), (4.75, -1.75)]),
            ],
        ),
        // Steuertrafo im Schaltschrank, Klingeltrafo im Haus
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
    ];
    alle.extend(crate::leitungsschutz::ls_schalter());
    alle.extend(crate::leitungsschutz::fi_schalter());
    alle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_sind_eindeutig() {
        let s = grundsymbole();
        assert_eq!(s.len(), 18);
        let mut namen: Vec<&str> = s.iter().map(|x| x.name.as_str()).collect();
        namen.sort();
        namen.dedup();
        assert_eq!(namen.len(), 18);
    }

    #[test]
    fn pins_liegen_auf_dem_raster_und_an_einer_linie() {
        let raster = ecad_core::Laenge::mm_f(2.5);
        for s in grundsymbole() {
            assert!(!s.grafik.is_empty(), "{} hat keine Grafik", s.name);
            for p in &s.pins {
                assert_eq!(
                    p.position.auf_raster(raster),
                    p.position,
                    "{}:{}",
                    s.name,
                    p.nummer
                );
                // Jeder Pin ist Endpunkt einer Linie (sonst sieht man den Anschluss nicht)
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
    fn kontakte_haben_pinpaare() {
        for s in grundsymbole().iter().filter(|s| s.art.ist_kontakt()) {
            assert_eq!(s.pins.len() % s.art.pins_je_kontakt(), 0, "{}", s.name);
        }
    }
}
