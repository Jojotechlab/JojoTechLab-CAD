//! Schutzgeräte, die Haus und Schaltschrank brauchen: LS-Schalter
//! (Leitungsschutzschalter) und FI-Schutzschalter (RCD).
//! Stil angelehnt an DIN EN 60617, eigene Zeichnung.
//!
//! ```text
//!   LS 1-polig      LS 3-polig        FI 2-polig
//!      x            x  x  x         ┌───\──\
//!       \      [I>]─\──\──\        [IΔ]─(|──|)   Summenstromwandler
//!      |            |  |  |             |  |
//! ```

use ecad_core::{Form, PinDef, Punkt, SymbolArt, SymbolDef};

use crate::grundsymbole::{pin, schliesser_bei, symbol};

/// Kleines Kreuz am festen Kontakt: Leistungsschalter-Funktion.
/// Klein genug, damit die Nummern 1, 3, 5 daneben lesbar bleiben.
fn kreuz_bei(x: f64) -> Vec<Form> {
    let d = 0.6;
    vec![
        Form::linie_mm(&[(x - d, -2.5 - d), (x + d, -2.5 + d)]),
        Form::linie_mm(&[(x - d, -2.5 + d), (x + d, -2.5 - d)]),
    ]
}

/// Lage der Pole: 10 mm Abstand, das Symbol sitzt in der Mitte.
fn pole(anzahl: i32) -> Vec<f64> {
    let erster = -5.0 * f64::from(anzahl - 1);
    (0..anzahl).map(|i| erster + 10.0 * f64::from(i)).collect()
}

/// Anschlüsse von links nach rechts: 1/2, 3/4, 5/6 … (ungerade oben).
/// `y` = Abstand der Anschlüsse von der Mitte.
fn anschluesse(pole: &[f64], y: f64) -> Vec<PinDef> {
    let mut pins = Vec::new();
    for x in pole {
        for y in [-y, y] {
            pins.push(PinDef {
                position: Punkt::mm_f(*x, y),
                ..pin(&(pins.len() + 1).to_string(), 0, 0)
            });
        }
    }
    pins
}

/// LS-Schalter mit mehreren Polen: gemeinsame Wirklinie nach links zum
/// magnetischen Auslöser "I>". Löst einer aus, schalten alle ab.
fn ls_mehrpolig(name: &str, anzahl: i32) -> SymbolDef {
    let pole = pole(anzahl);
    let mut grafik = Vec::new();
    for x in &pole {
        grafik.extend(schliesser_bei(*x));
        grafik.extend(kreuz_bei(*x));
    }
    let (links, rechts) = (pole[0] - 3.5, pole[pole.len() - 1] - 1.25);
    grafik.push(Form::linie_mm(&[(links, 0.0), (rechts, 0.0)]));
    grafik.push(Form::rechteck_mm((links - 3.0, -1.5), (links, 1.5)));
    grafik.push(Form::text_mm((links - 1.5, 0.0), "I>", 1.5));
    let pins = anschluesse(&pole, 5.0);
    symbol(name, "F", SymbolArt::Allgemein, pins, grafik)
}

/// Alle LS-Schalter, 1- bis 4-polig.
pub(crate) fn ls_schalter() -> [SymbolDef; 4] {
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
    [
        einpolig,
        ls_mehrpolig("ls_2polig", 2),
        ls_mehrpolig("ls_3polig", 3),
        ls_mehrpolig("ls_4polig", 4),
    ]
}

/// FI-Schutzschalter (RCD), 2- und 4-polig.
pub(crate) fn fi_schalter() -> [SymbolDef; 2] {
    [fi("fi_2polig", 2), fi("fi_4polig", 4)]
}

/// FI-Schutzschalter: Alle Leiter gehen durch den Summenstromwandler (Oval).
/// Kommt nicht der ganze Strom zurück, fließt er woanders (Fehlerstrom) und der
/// Schalter löst aus. Der PE geht außen vorbei, darum hat er hier keinen Anschluss.
///
/// Der letzte Pol ist N. Kein Kreuz am Kontakt: Ein FI allein schützt nicht vor
/// Überlast und Kurzschluss, dafür ist der LS-Schalter da.
fn fi(name: &str, anzahl: i32) -> SymbolDef {
    let pole = pole(anzahl);
    let (erster, letzter) = (pole[0], pole[pole.len() - 1]);
    let mut grafik = Vec::new();
    for x in &pole {
        grafik.push(Form::linie_mm(&[(*x, -7.5), (*x, -5.0)]));
        grafik.push(Form::linie_mm(&[(*x, 7.5), (*x, 0.0), (*x - 2.5, -4.5)]));
    }
    // Summenstromwandler: flaches Oval um alle Leiter
    let halb = |mitte: f64, von: i32| {
        (0..=8).map(move |i| {
            let w = f64::from(von + i * 180 / 8).to_radians();
            (mitte + 1.25 * w.cos(), 3.0 + 1.25 * w.sin())
        })
    };
    let links = erster - 1.0;
    let mut oval: Vec<(f64, f64)> = halb(links, 90).chain(halb(letzter + 1.0, 270)).collect();
    oval.push(oval[0]);
    grafik.push(Form::linie_mm(&oval));
    // Auslöser: vom Wandler nach links, von dort zur Wirklinie der Kontakte
    let kasten = erster - 4.5;
    grafik.push(Form::linie_mm(&[(links - 1.25, 3.0), (kasten, 3.0)]));
    grafik.push(Form::rechteck_mm((kasten - 4.5, 1.0), (kasten, 5.0)));
    grafik.push(Form::linie_mm(&[
        (kasten - 2.25, 1.0),
        (kasten - 2.25, -2.0),
        (letzter - 1.1, -2.0),
    ]));
    // "I" und ein gezeichnetes Dreieck: Das Zeichen Δ hat nicht jede Schrift
    grafik.push(Form::text_mm((kasten - 3.5, 3.0), "I", 2.5));
    let (x, y) = (kasten - 1.7, 3.0);
    grafik.push(Form::linie_mm(&[
        (x - 1.0, y + 0.9),
        (x, y - 0.9),
        (x + 1.0, y + 0.9),
        (x - 1.0, y + 0.9),
    ]));
    let mut pins = anschluesse(&pole, 7.5);
    let n = pins.len() - 2;
    for p in &mut pins[n..] {
        p.name = "N".into();
        p.name_zeigen = true;
    }
    symbol(name, "F", SymbolArt::Allgemein, pins, grafik)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anschluesse_fortlaufend_und_zehn_mm_auseinander() {
        for (s, anzahl) in ls_schalter()[1..]
            .iter()
            .chain(&fi_schalter())
            .zip([2, 3, 4, 2, 4])
        {
            assert_eq!(s.pins.len(), 2 * anzahl, "{}", s.name);
            for (i, p) in s.pins.iter().enumerate() {
                assert_eq!(p.nummer, (i + 1).to_string());
                assert_eq!(p.position.y.0 < 0, i % 2 == 0, "{}:{}", s.name, p.nummer);
            }
            let x = |i: usize| s.pins[i].position.x.als_mm();
            assert_eq!(x(2) - x(0), 10.0);
            assert_eq!(x(0), -x(2 * anzahl - 1), "{} sitzt mittig", s.name);
        }
    }

    #[test]
    fn neutralleiter_ist_der_letzte_pol_vom_fi() {
        for s in fi_schalter() {
            let namen: Vec<&str> = s.pins.iter().map(|p| p.name.as_str()).collect();
            let (vorne, hinten) = namen.split_at(namen.len() - 2);
            assert_eq!(hinten, ["N", "N"], "{}", s.name);
            assert!(vorne.iter().all(|n| n.is_empty()), "{}", s.name);
        }
    }
}
