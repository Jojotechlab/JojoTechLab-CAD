//! THT-Footprints (Durchsteckmontage): axial, radial, DIP, Stiftleiste, TO.

use ecad_core::{Footprint, Form, PadForm, Punkt};

use super::{fertig, rahmen, tht_pad};

/// Halbe Länge für Abstand Druck ↔ Pad.
const LUFT: f64 = 0.3;

/// Liegendes Bauteil mit zwei Drähten (Widerstand, Diode).
/// `diode`: Ring auf der Kathodenseite (Pad 1) in den Druck.
pub fn axial(
    name: &str,
    beschreibung: &str,
    raster: f64,
    laenge: f64,
    durchmesser: f64,
    bohrung: f64,
    diode: bool,
) -> Footprint {
    let pad = bohrung * 2.0;
    let x = raster / 2.0;
    let (l, d) = (laenge / 2.0, durchmesser / 2.0);
    let pads = vec![
        tht_pad("1", -x, 0.0, pad, pad, bohrung, PadForm::Rund),
        tht_pad("2", x, 0.0, pad, pad, bohrung, PadForm::Rund),
    ];
    let (dl, dd) = (l + 0.12, d + 0.12);
    let mut druck = vec![rahmen(-dl, -dd, dl, dd)];
    // Drähte vom Körper bis kurz vor das Pad
    let innen = x - pad / 2.0 - LUFT;
    if innen > dl {
        druck.push(Form::linie_mm(&[(-innen, 0.0), (-dl, 0.0)]));
        druck.push(Form::linie_mm(&[(dl, 0.0), (innen, 0.0)]));
    }
    if diode {
        let k = -dl + laenge * 0.15;
        druck.push(Form::linie_mm(&[(k, -dd), (k, dd)]));
        druck.push(Form::linie_mm(&[(k + 0.2, -dd), (k + 0.2, dd)]));
    }
    let umriss = vec![rahmen(-l, -d, l, d)];
    fertig(name, beschreibung, pads, druck, umriss, durchmesser)
}

/// Runde LED, Raster 2,54 mm. Pad 1 = Kathode (Abflachung im Druck).
pub fn led_rund(name: &str, durchmesser: f64) -> Footprint {
    let pads = vec![
        tht_pad("1", -1.27, 0.0, 1.8, 1.8, 0.9, PadForm::Rund),
        tht_pad("2", 1.27, 0.0, 1.8, 1.8, 0.9, PadForm::Rund),
    ];
    // Druck-Kreis muss um die Pads herum gehen
    let r = (durchmesser / 2.0 + 0.4).max(1.27 + 0.9 + 0.3);
    let fx = r * 0.92;
    let h = (r * r - fx * fx).sqrt();
    let druck = vec![
        // Bogen unten links → rechts herum → oben links
        Form::Bogen {
            mitte: Punkt::mm(0, 0),
            start: Punkt::mm_f(-fx, h),
            ende: Punkt::mm_f(-fx, -h),
        },
        // Abflachung = Kathode
        Form::linie_mm(&[(-fx, -h), (-fx, h)]),
    ];
    let umriss = vec![Form::kreis_mm((0.0, 0.0), durchmesser / 2.0 + 0.4)];
    let text = format!("LED rund {durchmesser} mm, Raster 2,54 mm, Pad 1 = Kathode");
    fertig(name, &text, pads, druck, umriss, durchmesser + 3.6)
}

/// Keramik-Scheibenkondensator.
pub fn keramik(name: &str, raster: f64) -> Footprint {
    let x = raster / 2.0;
    let pads = vec![
        tht_pad("1", -x, 0.0, 1.6, 1.6, 0.8, PadForm::Rund),
        tht_pad("2", x, 0.0, 1.6, 1.6, 0.8, PadForm::Rund),
    ];
    let (b, h) = (x + 0.6, 1.25);
    let druck = vec![rahmen(-b - 0.12, -h - 0.12, b + 0.12, h + 0.12)];
    let umriss = vec![rahmen(-b, -h, b, h)];
    let text = format!("Keramik-Kondensator, Raster {raster} mm");
    fertig(name, &text, pads, druck, umriss, 6.0)
}

/// Stehender Elko. Pad 1 = Plus (mit „+“ im Druck).
pub fn elko_radial(name: &str, durchmesser: f64, raster: f64) -> Footprint {
    let x = raster / 2.0;
    let pads = vec![
        tht_pad("1", -x, 0.0, 1.6, 1.6, 0.8, PadForm::Rund),
        tht_pad("2", x, 0.0, 1.6, 1.6, 0.8, PadForm::Rund),
    ];
    let r = durchmesser / 2.0;
    let (px, py) = (-x, -1.7);
    let druck = vec![
        Form::kreis_mm((0.0, 0.0), r + 0.12),
        Form::linie_mm(&[(px - 0.4, py), (px + 0.4, py)]),
        Form::linie_mm(&[(px, py - 0.4), (px, py + 0.4)]),
    ];
    let umriss = vec![Form::kreis_mm((0.0, 0.0), r)];
    let text = format!("Elko stehend, Ø {durchmesser} mm, Raster {raster} mm, Pad 1 = Plus");
    fertig(name, &text, pads, druck, umriss, durchmesser * 2.2)
}

/// DIL-Gehäuse mit `pins` Anschlüssen, Reihenabstand 7,62 mm.
/// Pad 1 oben links, Zählung gegen den Uhrzeigersinn.
pub fn dip(pins: usize) -> Footprint {
    let halb = pins / 2;
    let mitte = (halb as f64 - 1.0) / 2.0;
    let mut pads = Vec::new();
    for k in 0..halb {
        let y = (k as f64 - mitte) * 2.54;
        let nr = (k + 1).to_string();
        pads.push(tht_pad(&nr, -3.81, y, 2.4, 1.6, 0.8, PadForm::Oval));
    }
    for k in 0..halb {
        let y = (mitte - k as f64) * 2.54;
        let nr = (halb + k + 1).to_string();
        pads.push(tht_pad(&nr, 3.81, y, 2.4, 1.6, 0.8, PadForm::Oval));
    }
    let l = halb as f64 * 2.54 / 2.0;
    let (b, t) = (2.4, l + 0.25);
    let druck = vec![
        Form::linie_mm(&[(-b, -t), (-0.65, -t)]),
        // Kerbe oben = Pad-1-Seite
        Form::Bogen {
            mitte: Punkt::mm_f(0.0, -t),
            start: Punkt::mm_f(-0.65, -t),
            ende: Punkt::mm_f(0.65, -t),
        },
        Form::linie_mm(&[(0.65, -t), (b, -t), (b, t), (-b, t), (-b, -t)]),
    ];
    let umriss = vec![rahmen(-3.2, -l, 3.2, l)];
    let name = format!("DIP-{pins}");
    let text = format!("DIL-Gehäuse, {pins} Pins, Raster 2,54 mm, Reihen 7,62 mm");
    fertig(&name, &text, pads, druck, umriss, 4.5)
}

/// Stiftleiste, Raster 2,54 mm, `reihen` × `anzahl`.
/// Bei 2 Reihen: ungerade Nummern links, gerade rechts.
pub fn stiftleiste(reihen: usize, anzahl: usize) -> Footprint {
    let mitte_y = (anzahl as f64 - 1.0) / 2.0;
    let mitte_x = (reihen as f64 - 1.0) / 2.0;
    let mut pads = Vec::new();
    for zeile in 0..anzahl {
        for spalte in 0..reihen {
            let nr = (zeile * reihen + spalte + 1).to_string();
            let x = (spalte as f64 - mitte_x) * 2.54;
            let y = (zeile as f64 - mitte_y) * 2.54;
            pads.push(tht_pad(&nr, x, y, 1.7, 1.7, 1.0, PadForm::Rund));
        }
    }
    let (b, h) = (reihen as f64 * 1.27, anzahl as f64 * 1.27);
    let druck = vec![rahmen(-b - 0.12, -h - 0.12, b + 0.12, h + 0.12)];
    let umriss = vec![rahmen(-b, -h, b, h)];
    let name = format!("Stiftleiste-{reihen}x{anzahl:02}");
    let text = format!("Stiftleiste {reihen}×{anzahl}, Raster 2,54 mm");
    fertig(&name, &text, pads, druck, umriss, 8.5)
}

/// TO-92 (kleiner Transistor), drei Pads in einer Reihe.
pub fn to92() -> Footprint {
    let pads = (0..3)
        .map(|i| {
            let x = (i as f64 - 1.0) * 1.27;
            tht_pad(&(i + 1).to_string(), x, 0.0, 1.05, 1.5, 0.75, PadForm::Oval)
        })
        .collect();
    // D-Form: runde Rückseite oben, flache Seite unten
    let d_form = |r: f64, y: f64| {
        let x = (r * r - y * y).sqrt();
        vec![
            Form::Bogen {
                mitte: Punkt::mm(0, 0),
                start: Punkt::mm_f(x, y),
                ende: Punkt::mm_f(-x, y),
            },
            Form::linie_mm(&[(-x, y), (x, y)]),
        ]
    };
    fertig(
        "TO-92",
        "TO-92, Raster 1,27 mm. Pinfolge je nach Typ (EBC, CBE …): Datenblatt prüfen!",
        pads,
        d_form(2.55, 1.55),
        d_form(2.4, 1.4),
        5.0,
    )
}

/// TO-220 stehend (Spannungsregler, Leistungstransistor).
pub fn to220() -> Footprint {
    let pads = (0..3)
        .map(|i| {
            let x = (i as f64 - 1.0) * 2.54;
            tht_pad(&(i + 1).to_string(), x, 0.0, 1.9, 2.6, 1.1, PadForm::Oval)
        })
        .collect();
    let druck = vec![
        rahmen(-5.22, -3.22, 5.22, 1.72),
        // Kühlfahne hinten
        Form::linie_mm(&[(-5.22, -1.9), (5.22, -1.9)]),
    ];
    let umriss = vec![rahmen(-5.1, -3.1, 5.1, 1.6)];
    fertig(
        "TO-220",
        "TO-220 stehend, Raster 2,54 mm. Pinfolge je nach Typ: Datenblatt prüfen!",
        pads,
        druck,
        umriss,
        16.0,
    )
}
