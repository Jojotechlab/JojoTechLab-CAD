//! Bewegungsmelder, Klingel und Stecker für den Stromlaufplan (eigene Zeichnung).
//!
//! ```text
//!  Bewegungsmelder     Klingel       Stecker
//!      | L                | 1         ▌   ▌
//!   ┌──┴────┐            _|_        ┌─────────┐
//!   │ PIR  /│           (   )       └─┬──┬──┬─┘
//!   └┬────┬─┘            ─┬─o         L  N  PE
//!   N|    | 1             | 2
//! ```

use super::*;

pub(super) fn symbole() -> Vec<SymbolDef> {
    vec![bewegungsmelder(), klingel(), stecker()]
}

/// Bewegungsmelder mit drei Anschlüssen: L und N versorgen ihn, bei Bewegung
/// gibt er L an den Ausgang "1" weiter (am Gerät oft "L'" oder ein Pfeil).
fn bewegungsmelder() -> SymbolDef {
    let mut g = kasten(5.0, &[0.0], &[-2.5, 2.5]);
    g.push(Form::text_mm((-2.4, 0.2), "PIR", 1.8));
    // Kleiner Schließer: von L zum Ausgang
    g.push(Form::linie_mm(&[
        (0.0, -2.0),
        (0.0, -1.4),
        (2.5, -1.4),
        (2.5, -0.8),
    ]));
    g.push(Form::linie_mm(&[(2.5, 2.0), (2.5, 1.1), (1.4, -0.7)]));
    let pins = vec![pin("L", 0, -5), pin_2_5("N", false), pin_2_5("1", true)];
    symbol("bewegungsmelder_kontakt", "B", pins, g)
}

/// Klingel oder Gong: Glocke mit Klöppel. Meist an 8 V vom Klingeltrafo.
fn klingel() -> SymbolDef {
    let grafik = vec![
        Form::linie_mm(&[(0.0, -5.0), (0.0, -1.5)]),
        bogen((0.0, 1.0), 2.5, 180.0, 360.0),
        Form::linie_mm(&[(-2.5, 1.0), (2.5, 1.0)]),
        strich(0.0, 1.0),
        Form::scheibe_mm((1.5, 1.8), 0.6),
    ];
    let pins = vec![pin("1", 0, -5), pin("2", 0, 5)];
    symbol("klingel_2polig", "P", pins, grafik)
}

/// Schutzkontakt-Stecker am Anschlusskabel eines Geräts. Die Stifte zeigen nach oben
/// zur Steckdose, unten geht es ins Gerät. Im Grundriss gibt es ihn nicht.
fn stecker() -> SymbolDef {
    let mut g = vec![Form::linie_mm(&[
        (-7.0, 2.0),
        (-7.0, 0.5),
        (-4.0, -1.5),
        (4.0, -1.5),
        (7.0, 0.5),
        (7.0, 2.0),
        (-7.0, 2.0),
    ])];
    for x in [-2.0, 2.0] {
        let (a, b) = (x - 0.5, x + 0.5);
        g.push(Form::flaeche_mm(&[
            (a, -5.0),
            (b, -5.0),
            (b, -1.5),
            (a, -1.5),
        ]));
    }
    g.extend([-5.0, 0.0, 5.0].map(|x| strich(x, 2.0)));
    let pins = vec![pin("L", -5, 5), pin("N", 0, 5), pin("PE", 5, 5)];
    symbol("stecker_3polig", "X", pins, g)
}
