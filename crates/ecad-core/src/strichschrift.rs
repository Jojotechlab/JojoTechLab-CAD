//! Strichschrift: Text als Linienzüge (für Bestückungsdruck im Gerber, Plotter).
//!
//! Eigene, einfache Schrift auf einem Raster 4 × 6 (Breite × Höhe),
//! Y nach unten wie überall im Kern. Kleinbuchstaben werden groß geschrieben,
//! Umlaute ohne Punkte, unbekannte Zeichen als Kästchen.

use crate::geometrie::{Laenge, Punkt};

/// Striche eines Zeichens: Linienzüge, getrennt mit "|", Punkte "x,y".
fn striche(c: char) -> &'static str {
    match c.to_ascii_uppercase() {
        'A' | 'Ä' => "0,6 0,2 2,0 4,2 4,6|0,3 4,3",
        'B' => "0,0 0,6 3,6 4,5 4,4 3,3 0,3|0,0 3,0 4,1 4,2 3,3",
        'C' => "4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5",
        'D' => "0,0 0,6 2,6 4,4 4,2 2,0 0,0",
        'E' => "4,0 0,0 0,6 4,6|0,3 3,3",
        'F' => "4,0 0,0 0,6|0,3 3,3",
        'G' => "4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5 4,3 2,3",
        'H' => "0,0 0,6|4,0 4,6|0,3 4,3",
        'I' => "1,0 3,0|2,0 2,6|1,6 3,6",
        'J' => "4,0 4,5 3,6 1,6 0,5",
        'K' => "0,0 0,6|4,0 0,4|1,3 4,6",
        'L' => "0,0 0,6 4,6",
        'M' => "0,6 0,0 2,3 4,0 4,6",
        'N' => "0,6 0,0 4,6 4,0",
        'O' | 'Ö' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0",
        'P' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3",
        'Q' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0|2,4 4,6",
        'R' => "0,6 0,0 3,0 4,1 4,2 3,3 0,3|2,3 4,6",
        'S' => "4,1 3,0 1,0 0,1 0,2 1,3 3,3 4,4 4,5 3,6 1,6 0,5",
        'T' => "0,0 4,0|2,0 2,6",
        'U' | 'Ü' => "0,0 0,5 1,6 3,6 4,5 4,0",
        'V' => "0,0 2,6 4,0",
        'W' => "0,0 1,6 2,3 3,6 4,0",
        'X' => "0,0 4,6|4,0 0,6",
        'Y' => "0,0 2,3 4,0|2,3 2,6",
        'Z' => "0,0 4,0 0,6 4,6",
        '0' => "1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0|4,1 0,5",
        '1' => "1,1 2,0 2,6|1,6 3,6",
        '2' => "0,1 1,0 3,0 4,1 4,2 0,6 4,6",
        '3' => "0,1 1,0 3,0 4,1 4,2 3,3 4,4 4,5 3,6 1,6 0,5|1,3 3,3",
        '4' => "3,6 3,0 0,4 4,4",
        '5' => "4,0 0,0 0,3 3,3 4,4 4,5 3,6 1,6 0,5",
        '6' => "4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5 4,4 3,3 0,3",
        '7' => "0,0 4,0 1,6",
        '8' => "1,3 0,2 0,1 1,0 3,0 4,1 4,2 3,3 1,3 0,4 0,5 1,6 3,6 4,5 4,4 3,3",
        '9' => "0,5 1,6 3,6 4,5 4,1 3,0 1,0 0,1 0,2 1,3 4,3",
        '-' => "1,3 3,3",
        '+' => "1,3 3,3|2,2 2,4",
        ':' => "2,2 2,2|2,5 2,5",
        '.' | ',' => "2,6 2,6",
        '/' => "0,6 4,0",
        '_' => "0,6 4,6",
        '=' => "1,2 3,2|1,4 3,4",
        '(' => "3,0 2,1 2,5 3,6",
        ')' => "1,0 2,1 2,5 1,6",
        ' ' => "",
        _ => "0,0 4,0 4,6 0,6 0,0",
    }
}

/// Breite eines Textes in Rastereinheiten (Zeichen 4 + Abstand 2).
fn breite(n: usize) -> f64 {
    if n == 0 { 0.0 } else { n as f64 * 6.0 - 2.0 }
}

/// Text als Linienzüge, Mitte des Textes bei `mitte`, Zeichenhöhe `hoehe`.
pub fn text_striche(text: &str, mitte: Punkt, hoehe: Laenge) -> Vec<Vec<Punkt>> {
    let s = hoehe.als_mm() / 6.0;
    let zeichen: Vec<char> = text.chars().collect();
    let x0 = mitte.x.als_mm() - breite(zeichen.len()) * s / 2.0;
    let y0 = mitte.y.als_mm() - 3.0 * s;
    let mut linien = Vec::new();
    for (i, c) in zeichen.iter().enumerate() {
        let dx = x0 + i as f64 * 6.0 * s;
        for zug in striche(*c).split('|').filter(|z| !z.is_empty()) {
            let punkte: Vec<Punkt> = zug
                .split(' ')
                .filter_map(|p| {
                    let (x, y) = p.split_once(',')?;
                    let (x, y): (f64, f64) = (x.parse().ok()?, y.parse().ok()?);
                    Some(Punkt::mm_f(dx + x * s, y0 + y * s))
                })
                .collect();
            if !punkte.is_empty() {
                linien.push(punkte);
            }
        }
    }
    linien
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_zeichen_sind_gueltig() {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-+:./_=()ÄÖÜ?".chars() {
            for zug in striche(c).split('|') {
                for p in zug.split(' ') {
                    let (x, y) = p.split_once(',').unwrap();
                    let (x, y): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
                    assert!((0.0..=4.0).contains(&x) && (0.0..=6.0).contains(&y), "{c}");
                }
            }
        }
    }

    #[test]
    fn text_ist_mittig_und_hoch_genug() {
        let l = text_striche("H8H", Punkt::mm(10, 10), Laenge::mm(1));
        let alle: Vec<&Punkt> = l.iter().flatten().collect();
        let (min_x, max_x) = alle.iter().fold((f64::MAX, f64::MIN), |(a, b), p| {
            (a.min(p.x.als_mm()), b.max(p.x.als_mm()))
        });
        let (min_y, max_y) = alle.iter().fold((f64::MAX, f64::MIN), |(a, b), p| {
            (a.min(p.y.als_mm()), b.max(p.y.als_mm()))
        });
        // 3 Zeichen: Breite 16 Einheiten × 1/6 mm
        assert!((max_x - min_x - 16.0 / 6.0).abs() < 0.2);
        assert!(((min_x + max_x) / 2.0 - 10.0).abs() < 1e-6);
        assert!((max_y - min_y - 1.0).abs() < 1e-6);
        assert!(text_striche("  ", Punkt::mm(0, 0), Laenge::mm(1)).is_empty());
    }
}
