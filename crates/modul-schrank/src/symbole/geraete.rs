//! Schalter mit Dreh- und Schlüsselantrieb, Sensor, Magnetventil und
//! Frequenzumrichter (Stil angelehnt an DIN EN 60617, eigene Zeichnung).
//!
//! ```text
//!  Näherungsschalter    Magnetventil    Frequenzumrichter
//!       1 | BN              | A1         L1 L2 L3
//!     ┌───┴───┐      ▽   ┌──┴──┐        ┌─┴──┴──┴─┐
//!     │ ◇   / │      ├───┤     │        │3~  /  3~│── PE
//!     └┬─────┬┘      △   └──┬──┘        └─┬──┬──┬─┘
//!    4 |     | 3            | A2          U  V  W
//! ```

use super::*;

/// Diese Symbole stehen in der Leiste "Steuerung", der Umrichter im "Hauptstrom".
pub(super) fn symbole() -> Vec<SymbolDef> {
    vec![
        symbol(
            "wahlschalter",
            "S",
            SymbolArt::Schliesser,
            zweipol("13", "14"),
            {
                // Schließer mit Drehantrieb. Der Zacken heißt: Er rastet ein.
                let mut g = schliesser_bei(0.0);
                g.push(Form::linie_mm(&[
                    (-1.25, 0.0),
                    (-2.5, 0.0),
                    (-3.0, 0.9),
                    (-3.5, 0.0),
                    (-5.0, 0.0),
                ]));
                g.push(Form::linie_mm(&[
                    (-3.9, -1.25),
                    (-5.0, -1.25),
                    (-5.0, 1.25),
                    (-6.1, 1.25),
                ]));
                g
            },
        ),
        symbol(
            "schluesselschalter",
            "S",
            SymbolArt::Schliesser,
            zweipol("13", "14"),
            {
                // Schließer, der Betätiger ist ein Schlüssel: Griff links, Bart unten
                let mut g = schliesser_bei(0.0);
                g.push(Form::linie_mm(&[(-1.25, 0.0), (-5.25, 0.0)]));
                g.push(Form::kreis_mm((-6.5, 0.0), 1.25));
                g.push(Form::linie_mm(&[(-3.0, 0.0), (-3.0, 1.1)]));
                g.push(Form::linie_mm(&[(-3.75, 0.0), (-3.75, 1.1)]));
                g
            },
        ),
        naeherungsschalter(),
        symbol(
            "magnetventil",
            "M",
            SymbolArt::Allgemein,
            zweipol("A1", "A2"),
            vec![
                // Magnetspule, sie zieht am Ventil (zwei Dreiecke, Spitze an Spitze)
                Form::linie_mm(&[(0.0, -5.0), (0.0, -2.0)]),
                Form::rechteck_mm((-3.75, -2.0), (3.75, 2.0)),
                Form::linie_mm(&[(0.0, 2.0), (0.0, 5.0)]),
                Form::linie_mm(&[(-3.75, 0.0), (-7.0, 0.0)]),
                Form::linie_mm(&[
                    (-8.5, -2.5),
                    (-5.5, -2.5),
                    (-8.5, 2.5),
                    (-5.5, 2.5),
                    (-8.5, -2.5),
                ]),
            ],
        ),
        frequenzumrichter(),
    ]
}

/// Näherungsschalter mit drei Leitungen, plusschaltend (PNP): 1 braun = Plus,
/// 4 schwarz = Ausgang, 3 blau = Minus. Der Ausgang führt Plus, wenn er etwas erkennt.
fn naeherungsschalter() -> SymbolDef {
    let ader = |nummer: &str, farbe: &str, x, y| PinDef {
        name: farbe.into(),
        name_zeigen: true,
        ..pin(nummer, x, y)
    };
    let pins = vec![
        ader("1", "BN", 0, -5),
        ader("4", "BK", -5, 5),
        ader("3", "BU", 5, 5),
    ];
    let grafik = vec![
        Form::linie_mm(&[(0.0, -5.0), (0.0, -2.0)]),
        Form::rechteck_mm((-7.0, -2.0), (7.0, 2.0)),
        Form::linie_mm(&[(-5.0, 2.0), (-5.0, 5.0)]),
        Form::linie_mm(&[(5.0, 2.0), (5.0, 5.0)]),
        // Raute = reagiert auf Annäherung
        Form::linie_mm(&[
            (-5.0, 0.0),
            (-3.5, -1.5),
            (-2.0, 0.0),
            (-3.5, 1.5),
            (-5.0, 0.0),
        ]),
        // Kleiner Schließer
        Form::linie_mm(&[(-2.0, 0.0), (1.5, 0.0)]),
        Form::linie_mm(&[(2.0, 1.5), (2.0, 0.75), (1.0, -0.75)]),
        Form::linie_mm(&[(2.0, -1.5), (2.0, -0.75)]),
    ];
    symbol(
        "naeherungsschalter",
        "B",
        SymbolArt::Allgemein,
        pins,
        grafik,
    )
}

/// Frequenzumrichter, nur der Leistungsteil: Netz oben, Motor unten. Pole in einer
/// Linie mit Schütz und Motor. Steuerklemmen sind bei jedem Hersteller anders.
fn frequenzumrichter() -> SymbolDef {
    let mut pins = Vec::new();
    let mut g = vec![
        Form::rechteck_mm((-12.5, -5.0), (12.5, 5.0)),
        Form::linie_mm(&[(-12.5, 5.0), (12.5, -5.0)]),
        Form::text_mm((-7.5, -2.25), "3~", 2.5),
        Form::text_mm((7.5, 2.25), "3~", 2.5),
    ];
    // Reihenfolge wie bei den anderen dreipoligen Geräten: Netz/Motor je Pol
    for (x, netz, motor) in [(-10, "L1", "U"), (0, "L2", "V"), (10, "L3", "W")] {
        pins.extend([pin(netz, x, -10), pin(motor, x, 10)]);
        let x = x as f64;
        g.push(Form::linie_mm(&[(x, -10.0), (x, -5.0)]));
        g.push(Form::linie_mm(&[(x, 10.0), (x, 5.0)]));
    }
    pins.push(PinDef {
        position: Punkt::mm_f(17.5, 0.0),
        ..pin("PE", 0, 0)
    });
    g.push(Form::linie_mm(&[(17.5, 0.0), (12.5, 0.0)]));
    symbol("frequenzumrichter", "T", SymbolArt::Allgemein, pins, g)
}
