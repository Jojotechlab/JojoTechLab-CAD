//! Bastel-Symbole für Hobby-Schaltungen (Stil nach DIN EN 60617, eigene Zeichnung).
//!
//! Zweipole stehen senkrecht: Anschluss oben bei (0, -5) mm, unten bei (0, 5) mm.
//!
//! ```text
//!  Widerstand  Kondensator  Diode   LED      Batterie
//!     |            |          |      |  ↗      |
//!    [ ]          ───        \/     \/ ↗      ───
//!     |           ───        ──     ──         ─
//!     |            |          |      |         |
//! ```

use ecad_core::{Fehler, Form, Id, Lage, PinDef, Projekt, Punkt, SymbolDef, WERT};

use crate::symbole::{bogen, pin, symbol};

/// Werkzeug-Leiste "Bastel" im Reiter Haus: (Symbolname, Anzeigename).
pub const BASTEL: [(&str, &str); 12] = [
    ("widerstand", "Widerstand"),
    ("potentiometer", "Potentiometer"),
    ("kondensator", "Kondensator"),
    ("elko", "Elko (gepolt)"),
    ("induktivitaet", "Spule / Induktivität"),
    ("diode", "Diode"),
    ("led", "LED"),
    ("transistor_npn", "Transistor NPN"),
    ("transistor_pnp", "Transistor PNP"),
    ("batterie", "Batterie"),
    ("lautsprecher", "Lautsprecher"),
    ("gleichstrommotor", "Gleichstrommotor"),
];

/// Anschluss mit Kommazahl (z. B. 2,5 mm).
pub(crate) fn pin_f(nummer: &str, x: f64, y: f64) -> PinDef {
    PinDef {
        nummer: nummer.into(),
        name: String::new(),
        position: Punkt::mm_f(x, y),
        ..Default::default()
    }
}

/// Pfeilspitze bei `spitze`, die in Richtung `richtung` zeigt.
fn pfeil(spitze: (f64, f64), richtung: (f64, f64)) -> Form {
    let laenge = (richtung.0.powi(2) + richtung.1.powi(2)).sqrt();
    let (dx, dy) = (richtung.0 / laenge, richtung.1 / laenge);
    let flanke = |winkel: f64| {
        let (s, c) = winkel.to_radians().sin_cos();
        // Richtung drehen und 1 mm zurück
        let (rx, ry) = (dx * c - dy * s, dx * s + dy * c);
        (spitze.0 - rx, spitze.1 - ry)
    };
    Form::linie_mm(&[flanke(25.0), spitze, flanke(-25.0)])
}

/// Zuleitungen oben und unten bis `oben` / `unten` (y in mm).
fn enden(oben: f64, unten: f64) -> Vec<Form> {
    vec![
        Form::linie_mm(&[(0.0, -5.0), (0.0, oben)]),
        Form::linie_mm(&[(0.0, 5.0), (0.0, unten)]),
    ]
}

fn widerstand_grafik() -> Vec<Form> {
    let mut g = enden(-3.5, 3.5);
    g.push(Form::rechteck_mm((-1.25, -3.5), (1.25, 3.5)));
    g
}

fn diode_grafik() -> Vec<Form> {
    let mut g = enden(-1.25, 1.25);
    // Dreieck zeigt nach unten (Anode oben, Kathode unten)
    g.push(Form::linie_mm(&[
        (-1.75, -1.25),
        (1.75, -1.25),
        (0.0, 1.25),
        (-1.75, -1.25),
    ]));
    g.push(Form::linie_mm(&[(-1.75, 1.25), (1.75, 1.25)]));
    g
}

/// Transistor: Basis links, Kollektor oben, Emitter unten.
/// `npn` = Emitter-Pfeil zeigt nach außen, sonst nach innen.
fn transistor_grafik(npn: bool) -> Vec<Form> {
    let mut g = vec![
        Form::linie_mm(&[(-5.0, 0.0), (-1.25, 0.0)]),
        Form::linie_mm(&[(-1.25, -2.0), (-1.25, 2.0)]),
        Form::linie_mm(&[(2.5, -5.0), (2.5, -3.0), (-1.25, -0.75)]),
        Form::linie_mm(&[(2.5, 5.0), (2.5, 3.0), (-1.25, 0.75)]),
        Form::kreis_mm((0.5, 0.0), 3.75),
    ];
    let richtung = (3.75, 2.25);
    if npn {
        g.push(pfeil((2.5, 3.0), richtung));
    } else {
        g.push(pfeil((0.0, 1.5), (-richtung.0, -richtung.1)));
    }
    g
}

/// Alle Bastel-Symbole. Kennbuchstaben nach IEC 81346-2 (nicht mehr das alte "V"
/// für Halbleiter): Diode R (begrenzen), LED P (anzeigen), Transistor K (Signal).
pub fn bastelsymbole() -> Vec<SymbolDef> {
    let zweipol = |a: &str, b: &str| vec![pin(a, 0, -5), pin(b, 0, 5)];
    vec![
        symbol("widerstand", "R", zweipol("1", "2"), widerstand_grafik()),
        symbol(
            "potentiometer",
            "R",
            vec![pin("1", 0, -5), pin("2", 0, 5), pin("3", 5, 0)],
            {
                let mut g = widerstand_grafik();
                // Schleifer: Pfeil von rechts auf den Widerstand
                g.push(Form::linie_mm(&[(5.0, 0.0), (1.25, 0.0)]));
                g.push(pfeil((1.25, 0.0), (-1.0, 0.0)));
                g
            },
        ),
        symbol("kondensator", "C", zweipol("1", "2"), {
            let mut g = enden(-0.75, 0.75);
            g.push(Form::linie_mm(&[(-2.5, -0.75), (2.5, -0.75)]));
            g.push(Form::linie_mm(&[(-2.5, 0.75), (2.5, 0.75)]));
            g
        }),
        symbol("elko", "C", zweipol("+", "-"), {
            // Plus-Platte als schmales Rechteck
            let mut g = enden(-1.25, 0.75);
            g.push(Form::rechteck_mm((-2.5, -1.25), (2.5, -0.5)));
            g.push(Form::linie_mm(&[(-2.5, 0.75), (2.5, 0.75)]));
            g.push(Form::text_mm((-3.0, -2.75), "+", 2.5));
            g
        }),
        symbol("induktivitaet", "R", zweipol("1", "2"), {
            // Vier Halbkreise nach rechts
            let mut g = enden(-4.0, 4.0);
            for y in [-3.0, -1.0, 1.0, 3.0] {
                g.push(bogen((0.0, y), 1.0, -90.0, 90.0));
            }
            g
        }),
        symbol("diode", "R", zweipol("A", "K"), diode_grafik()),
        symbol("led", "P", zweipol("A", "K"), {
            let mut g = diode_grafik();
            // Zwei Pfeile nach außen: Licht
            g.push(Form::linie_mm(&[(2.25, -0.25), (3.75, -1.75)]));
            g.push(pfeil((3.75, -1.75), (1.0, -1.0)));
            g.push(Form::linie_mm(&[(2.75, 1.0), (4.25, -0.5)]));
            g.push(pfeil((4.25, -0.5), (1.0, -1.0)));
            g
        }),
        symbol(
            "transistor_npn",
            "K",
            vec![pin("B", -5, 0), pin_f("C", 2.5, -5.0), pin_f("E", 2.5, 5.0)],
            transistor_grafik(true),
        ),
        symbol(
            "transistor_pnp",
            "K",
            vec![pin("B", -5, 0), pin_f("C", 2.5, -5.0), pin_f("E", 2.5, 5.0)],
            transistor_grafik(false),
        ),
        symbol("batterie", "G", zweipol("+", "-"), {
            // Lange Platte = Plus, kurze dicke Platte = Minus
            let mut g = enden(-0.75, 1.0);
            g.push(Form::linie_mm(&[(-2.5, -0.75), (2.5, -0.75)]));
            g.push(Form::rechteck_mm((-1.25, 0.5), (1.25, 1.0)));
            g.push(Form::text_mm((3.0, -2.25), "+", 2.5));
            g
        }),
        symbol("lautsprecher", "B", zweipol("1", "2"), {
            let mut g = enden(-2.5, 2.5);
            g.push(Form::rechteck_mm((-1.25, -2.5), (1.25, 2.5)));
            g.push(Form::linie_mm(&[
                (1.25, -2.5),
                (4.0, -4.5),
                (4.0, 4.5),
                (1.25, 2.5),
            ]));
            g
        }),
        symbol("gleichstrommotor", "M", zweipol("1", "2"), {
            let mut g = enden(-3.75, 3.75);
            g.push(Form::kreis_mm((0.0, 0.0), 3.75));
            g.push(Form::text_mm((0.0, -0.75), "M", 3.0));
            g.push(Form::text_mm((0.0, 2.0), "=", 2.5));
            g
        }),
    ]
}

/// Beispielblatt "Bastelschaltung LED": Batterie, Taster, Vorwiderstand, LED.
pub fn beispiel_blatt(projekt: &mut Projekt) -> Result<Id, Fehler> {
    crate::symbole_hinzufuegen(projekt);
    // Taster kommt aus den Grundsymbolen
    if !projekt.symbole.contains_key("taster")
        && let Some(t) = ecad_lib::grundsymbole()
            .into_iter()
            .find(|s| s.name == "taster")
    {
        projekt.symbol_hinzufuegen(t)?;
    }
    let b = projekt.blatt_anlegen("Bastelschaltung LED");
    let mut setzen = |symbol: &str, x: i64, y: i64| -> Result<Id, Fehler> {
        let kb = projekt.symbole[symbol].kennbuchstabe.clone();
        let bmk = projekt.naechstes_kennzeichen(&kb);
        projekt.bauteil_setzen(b, symbol, bmk, Lage::bei(Punkt::mm(x, y)))
    };
    let batterie = setzen("batterie", 60, 80)?;
    setzen("taster", 100, 60)?;
    let widerstand = setzen("widerstand", 100, 80)?;
    setzen("led", 100, 110)?;
    // Vorwiderstand: (9 V - 2 V an der LED) / 15 mA, nächster Normwert 470 Ohm
    projekt.daten_setzen(batterie, WERT, "9 V")?;
    projekt.daten_setzen(widerstand, WERT, "470")?;
    let leitungen: [&[(i64, i64)]; 4] = [
        &[(60, 75), (60, 45), (100, 45), (100, 55)],
        &[(100, 65), (100, 75)],
        &[(100, 85), (100, 105)],
        &[(100, 115), (100, 130), (60, 130), (60, 85)],
    ];
    for l in leitungen {
        let punkte: Vec<Punkt> = l.iter().map(|&(x, y)| Punkt::mm(x, y)).collect();
        projekt.leitung_ziehen(b, &punkte)?;
    }
    Ok(b)
}

/// Symbole ohne Anschlussnummern zeichnen? Nur Transistoren zeigen B/C/E.
/// (Elko und Batterie haben das "+" schon in der Grafik.)
pub fn ohne_nummern(symbol: &str) -> bool {
    BASTEL.iter().any(|(n, _)| *n == symbol)
        && !matches!(symbol, "transistor_npn" | "transistor_pnp")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_passt_und_pins_liegen_richtig() {
        let s = bastelsymbole();
        let namen: Vec<&str> = s.iter().map(|x| x.name.as_str()).collect();
        let palette: Vec<&str> = BASTEL.iter().map(|(n, _)| *n).collect();
        assert_eq!(namen, palette);
        let raster = ecad_core::Laenge::mm_f(2.5);
        for sym in &s {
            for p in &sym.pins {
                assert_eq!(
                    p.position.auf_raster(raster),
                    p.position,
                    "{}:{}",
                    sym.name,
                    p.nummer
                );
                let beruehrt = sym.grafik.iter().any(|f| match f {
                    Form::Linie { punkte } => {
                        punkte.first() == Some(&p.position) || punkte.last() == Some(&p.position)
                    }
                    _ => false,
                });
                assert!(
                    beruehrt,
                    "{}:{} hat keine Anschlusslinie",
                    sym.name, p.nummer
                );
            }
        }
    }

    #[test]
    fn beispiel_ist_ein_geschlossener_kreis() {
        let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
        let b = beispiel_blatt(&mut p).unwrap();
        let netze = ecad_core::netzliste(&p, b).unwrap();
        assert!(netze.offene_pins.is_empty(), "{:?}", netze.offene_pins);
        assert_eq!(netze.netze.len(), 4);
    }

    #[test]
    fn keine_namensgleichheit() {
        let mut alle: Vec<String> = ecad_lib::grundsymbole()
            .into_iter()
            .map(|s| s.name)
            .collect();
        alle.extend(crate::installationssymbole().into_iter().map(|s| s.name));
        for s in bastelsymbole() {
            assert!(!alle.contains(&s.name), "{} gibt es schon", s.name);
        }
    }
}
