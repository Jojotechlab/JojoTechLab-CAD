//! LS-Schalter (Leitungsschutzschalter), 1- und 3-polig: brauchen Haus und
//! Schaltschrank (Stil angelehnt an DIN EN 60617, eigene Zeichnung).
//!
//! ```text
//!   LS 1-polig      LS 3-polig
//!      x            x  x  x
//!       \      [I>]─\──\──\
//!      |            |  |  |
//! ```

use ecad_core::{Form, SymbolArt, SymbolDef};

use crate::grundsymbole::{pin, schliesser_bei, symbol};

/// Kleines Kreuz am festen Kontakt: Leistungsschalter-Funktion.
fn kreuz_bei(x: f64) -> Vec<Form> {
    let d = 0.9;
    vec![
        Form::linie_mm(&[(x - d, -2.5 - d), (x + d, -2.5 + d)]),
        Form::linie_mm(&[(x - d, -2.5 + d), (x + d, -2.5 - d)]),
    ]
}

pub(crate) fn ls_schalter() -> [SymbolDef; 2] {
    let einpolig = symbol(
        "ls_1polig",
        "F",
        SymbolArt::Allgemein,
        vec![pin("1", 0, -5), pin("2", 0, 5)],
        // Nach Jojos Zeichnung: Zunge, Auslöser-Zickzack mit Pfeil, Kreuz am festen Kontakt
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
        ],
    );
    // Drei Pole, gemeinsame Wirklinie nach links zum magnetischen Auslöser "I>"
    let mut grafik = Vec::new();
    let mut pins = Vec::new();
    for (x, oben, unten) in [(-10, "1", "2"), (0, "3", "4"), (10, "5", "6")] {
        pins.extend([pin(oben, x, -5), pin(unten, x, 5)]);
        grafik.extend(schliesser_bei(x as f64));
        grafik.extend(kreuz_bei(x as f64));
    }
    grafik.push(Form::linie_mm(&[(-13.5, 0.0), (8.75, 0.0)]));
    grafik.push(Form::rechteck_mm((-16.5, -1.5), (-13.5, 1.5)));
    grafik.push(Form::text_mm((-15.0, 0.0), "I>", 1.5));
    let dreipolig = symbol("ls_3polig", "F", SymbolArt::Allgemein, pins, grafik);
    [einpolig, dreipolig]
}
