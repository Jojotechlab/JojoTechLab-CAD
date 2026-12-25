//! Eingebaute Grund-Footprints (eigene Umsetzung, Maße aus Normgehäusen).
//!
//! Alle Footprints haben den Ursprung in der Bauteil-Mitte (gut zum Drehen).
//! Pad 1 ist bei THT eckig, damit man es auf der Platine erkennt.
//!
//! ```text
//!  THT (durchgesteckt)              SMD (aufgelötet)
//!  ┌──────────────┐                 ┌──┐ ┌────┐ ┌──┐
//!  │ ■1        ●2 │  Bohrung        │1 │ │Body│ │2 │
//!  └──────────────┘                 └──┘ └────┘ └──┘
//! ```

mod smd;
mod tht;

use ecad_core::{Footprint, Form, Laenge, Pad, PadArt, PadForm, Punkt};

pub use smd::{chip, soic, sot23};
pub use tht::{axial, dip, elko_radial, keramik, led_rund, stiftleiste, to92, to220};

/// Abstand Courtyard um Pads und Körper (0,25 mm).
const COURTYARD_RAND: f64 = 0.25;

/// THT-Pad: Pad 1 eckig, alle anderen in der angegebenen Form.
pub(crate) fn tht_pad(
    nr: &str,
    x: f64,
    y: f64,
    b: f64,
    h: f64,
    bohrung: f64,
    form: PadForm,
) -> Pad {
    Pad {
        nummer: nr.into(),
        position: Punkt::mm_f(x, y),
        groesse: Punkt::mm_f(b, h),
        form: if nr == "1" { PadForm::Rechteck } else { form },
        art: PadArt::Tht {
            bohrung: Laenge::mm_f(bohrung),
        },
    }
}

/// SMD-Pad mit runden Ecken.
pub(crate) fn smd_pad(nr: &str, x: f64, y: f64, b: f64, h: f64) -> Pad {
    Pad {
        nummer: nr.into(),
        position: Punkt::mm_f(x, y),
        groesse: Punkt::mm_f(b, h),
        form: PadForm::Abgerundet,
        art: PadArt::Smd,
    }
}

/// Geschlossenes Rechteck als Linienzug (für Druck).
pub(crate) fn rahmen(x0: f64, y0: f64, x1: f64, y1: f64) -> Form {
    Form::linie_mm(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)])
}

/// Footprint fertig bauen: Courtyard aus Pads + Körper + Rand berechnen.
pub(crate) fn fertig(
    name: &str,
    beschreibung: &str,
    pads: Vec<Pad>,
    druck: Vec<Form>,
    umriss: Vec<Form>,
    hoehe_mm: f64,
) -> Footprint {
    let mut fp = Footprint {
        name: name.into(),
        beschreibung: beschreibung.into(),
        pads,
        druck,
        umriss,
        courtyard: (Punkt::default(), Punkt::default()),
        hoehe: Laenge::mm_f(hoehe_mm),
    };
    // Grenzen ohne Druck: Courtyard richtet sich nach Kupfer und Körper
    let mut ecken = Vec::new();
    for p in &fp.pads {
        let (a, b) = p.grenzen();
        ecken.extend([a, b]);
    }
    for f in &fp.umriss {
        let (a, b) = f.grenzen();
        ecken.extend([a, b]);
    }
    let rand = Laenge::mm_f(COURTYARD_RAND);
    // Auf 0,05 mm runden, damit die Werte glatt bleiben
    let r = Laenge::mm_f(0.05);
    let min = |f: fn(&Punkt) -> Laenge| ecken.iter().map(f).min().unwrap_or_default();
    let max = |f: fn(&Punkt) -> Laenge| ecken.iter().map(f).max().unwrap_or_default();
    let ab = |l: Laenge| Laenge(l.0.div_euclid(r.0) * r.0);
    let auf = |l: Laenge| Laenge(-((-l.0).div_euclid(r.0) * r.0));
    fp.courtyard = (
        Punkt::neu(ab(min(|p| p.x) - rand), ab(min(|p| p.y) - rand)),
        Punkt::neu(auf(max(|p| p.x) + rand), auf(max(|p| p.y) + rand)),
    );
    fp
}

/// Alle eingebauten Footprints.
pub fn grundfootprints() -> Vec<Footprint> {
    vec![
        axial(
            "R-axial-RM7.62",
            "Widerstand 0204 liegend",
            7.62,
            3.6,
            1.6,
            0.8,
            false,
        ),
        axial(
            "R-axial-RM10.16",
            "Widerstand 0207 liegend",
            10.16,
            6.3,
            2.5,
            0.8,
            false,
        ),
        axial(
            "Diode-DO41",
            "Diode DO-41 liegend, Pad 1 = Kathode",
            10.16,
            5.2,
            2.7,
            1.0,
            true,
        ),
        led_rund("LED-3mm", 3.0),
        led_rund("LED-5mm", 5.0),
        keramik("C-Scheibe-RM5.08", 5.08),
        elko_radial("Elko-D5-RM2.0", 5.0, 2.0),
        elko_radial("Elko-D8-RM3.5", 8.0, 3.5),
        dip(8),
        dip(14),
        dip(16),
        stiftleiste(1, 2),
        stiftleiste(1, 3),
        stiftleiste(1, 4),
        stiftleiste(2, 5),
        to92(),
        to220(),
        chip("SMD-0603", 0.8, 0.9, 0.95, 1.6, 0.8),
        chip("SMD-0805", 0.95, 1.0, 1.45, 2.0, 1.25),
        chip("SMD-1206", 1.45, 1.15, 1.8, 3.2, 1.6),
        soic(8),
        sot23(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_grundfootprints_sind_gueltig() {
        let liste = grundfootprints();
        assert!(liste.len() >= 15);
        for fp in &liste {
            assert!(fp.pruefen().is_empty(), "{}: {:?}", fp.name, fp.pruefen());
        }
    }

    #[test]
    fn namen_sind_eindeutig() {
        let mut namen: Vec<_> = grundfootprints().into_iter().map(|f| f.name).collect();
        let anzahl = namen.len();
        namen.sort();
        namen.dedup();
        assert_eq!(namen.len(), anzahl);
    }

    #[test]
    fn pads_ueberlappen_nicht() {
        // Pads mit verschiedener Nummer dürfen sich nicht berühren
        for fp in grundfootprints() {
            for (i, a) in fp.pads.iter().enumerate() {
                for b in &fp.pads[i + 1..] {
                    if a.nummer == b.nummer {
                        continue;
                    }
                    let (a0, a1) = a.grenzen();
                    let (b0, b1) = b.grenzen();
                    let trennt = a1.x <= b0.x || b1.x <= a0.x || a1.y <= b0.y || b1.y <= a0.y;
                    assert!(trennt, "{}: Pad {} und {}", fp.name, a.nummer, b.nummer);
                }
            }
        }
    }

    #[test]
    fn courtyard_ist_auf_raster() {
        let fp = dip(8);
        let r = Laenge::mm_f(0.05).0;
        for l in [
            fp.courtyard.0.x,
            fp.courtyard.0.y,
            fp.courtyard.1.x,
            fp.courtyard.1.y,
        ] {
            assert_eq!(l.0 % r, 0);
        }
    }
}
