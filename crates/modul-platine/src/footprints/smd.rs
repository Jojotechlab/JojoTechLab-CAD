//! SMD-Footprints (Oberflächenmontage): Chip-Bauformen, SOIC, SOT-23.

use ecad_core::{Footprint, Form};

use super::{fertig, rahmen, smd_pad};

/// Zweipoliges Chip-Bauteil (Widerstand/Kondensator 0603, 0805, 1206 …).
/// `abstand` = halber Abstand der Pad-Mitten, `koerper_*` = echte Größe.
pub fn chip(
    name: &str,
    abstand: f64,
    pad_b: f64,
    pad_h: f64,
    koerper_l: f64,
    koerper_b: f64,
) -> Footprint {
    let pads = vec![
        smd_pad("1", -abstand, 0.0, pad_b, pad_h),
        smd_pad("2", abstand, 0.0, pad_b, pad_h),
    ];
    // Druck: nur zwei kurze Striche oben und unten (zwischen den Pads)
    let x = (abstand - pad_b / 2.0 - 0.15).max(0.1);
    let y = pad_h / 2.0 + 0.2;
    let druck = vec![
        Form::linie_mm(&[(-x, -y), (x, -y)]),
        Form::linie_mm(&[(-x, y), (x, y)]),
    ];
    let (l, b) = (koerper_l / 2.0, koerper_b / 2.0);
    let umriss = vec![rahmen(-l, -b, l, b)];
    let text = format!("SMD-Chip {koerper_l} × {koerper_b} mm (R, C)");
    fertig(name, &text, pads, druck, umriss, koerper_b.min(1.0))
}

/// SOIC mit `pins` Anschlüssen, Raster 1,27 mm, Körper 3,9 mm breit.
pub fn soic(pins: usize) -> Footprint {
    let halb = pins / 2;
    let mitte = (halb as f64 - 1.0) / 2.0;
    let mut pads = Vec::new();
    for k in 0..halb {
        let y = (k as f64 - mitte) * 1.27;
        pads.push(smd_pad(&(k + 1).to_string(), -2.7, y, 1.55, 0.6));
    }
    for k in 0..halb {
        let y = (mitte - k as f64) * 1.27;
        pads.push(smd_pad(&(halb + k + 1).to_string(), 2.7, y, 1.55, 0.6));
    }
    let l = (halb as f64 * 1.27).max(4.9) / 2.0;
    let druck = vec![
        rahmen(-1.85, -l - 0.12, 1.85, l + 0.12),
        // Punkt bei Pad 1
        Form::kreis_mm((-1.3, -l + 0.5), 0.2),
    ];
    let umriss = vec![rahmen(-1.95, -l, 1.95, l)];
    let name = format!("SOIC-{pins}");
    let text = format!("SOIC, {pins} Pins, Raster 1,27 mm, Körper 3,9 mm");
    fertig(&name, &text, pads, druck, umriss, 1.75)
}

/// SOT-23, drei Pads (zwei unten, eins oben).
pub fn sot23() -> Footprint {
    let pads = vec![
        smd_pad("1", -0.95, 1.1, 0.6, 0.9),
        smd_pad("2", 0.95, 1.1, 0.6, 0.9),
        smd_pad("3", 0.0, -1.1, 0.6, 0.9),
    ];
    let druck = vec![
        Form::linie_mm(&[(-0.4, -0.75), (-0.8, -0.75), (-0.8, 0.3)]),
        Form::linie_mm(&[(0.4, -0.75), (0.8, -0.75), (0.8, 0.3)]),
    ];
    let umriss = vec![rahmen(-1.45, -0.65, 1.45, 0.65)];
    fertig(
        "SOT-23",
        "SOT-23, 3 Pads. Pinfolge je nach Typ: Datenblatt prüfen!",
        pads,
        druck,
        umriss,
        1.1,
    )
}
