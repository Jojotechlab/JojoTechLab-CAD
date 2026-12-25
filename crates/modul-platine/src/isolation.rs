//! Luft- und Kriechstrecken: Mindestabstand zwischen Netzen mit Spannung.
//!
//! Richtwerte (eigene Tabellen nach öffentlich bekannten Werten):
//! - Luftstrecke: IPC-2221, Spalte B2 (außen, ohne Lack, bis 3050 m),
//!   Spannung als Scheitelwert (Effektivwert × 1,414, Gleichspannung wird so
//!   etwas strenger behandelt)
//! - Kriechstrecke: IEC 60664-1, Verschmutzungsgrad 2, Werkstoffgruppe III
//!   (übliches FR4), nächsthöhere Zeile der Tabelle
//! - Spannung eines Netzes = höchste Spannung, die es gegen andere Netze
//!   haben kann. Bei 230 V also L UND N mit 230 V eintragen.
//! - Zwischen zwei Netzen gilt die größere der beiden Spannungen (sicher).
//! - Verstärkte Isolierung (doppelter Wert), wenn ein Netz über 50 V liegt
//!   und das andere Schutzkleinspannung ist (≤ 50 V, z. B. SELV-Seite)
//!
//! ⚠ Nur ein Hilfsmittel! Die gültige Norm des Geräts (z. B. EN 62368-1,
//! EN 60335-1), Überspannungskategorie und Höhe können mehr verlangen.
//! Netzspannung auf der Platine immer von einer Elektrofachkraft prüfen lassen.

use ecad_core::Platine;

/// Grenze der Schutzkleinspannung in Volt.
pub const KLEINSPANNUNG: u32 = 50;

/// Luftstrecke nach IPC-2221 B2 in mm (Scheitelwert in V).
pub fn luftstrecke(scheitel: f64) -> f64 {
    match scheitel {
        u if u <= 30.0 => 0.1,
        u if u <= 150.0 => 0.6,
        u if u <= 300.0 => 1.25,
        u if u <= 500.0 => 2.5,
        u => 2.5 + (u - 500.0) * 0.005,
    }
}

/// Kriechstrecke nach IEC 60664-1 (VG 2, Gruppe III) in mm, Effektivwert in V.
pub fn kriechstrecke(effektiv: f64) -> f64 {
    const TABELLE: [(f64, f64); 14] = [
        (50.0, 1.2),
        (63.0, 1.25),
        (80.0, 1.3),
        (100.0, 1.4),
        (125.0, 1.5),
        (160.0, 1.6),
        (200.0, 2.0),
        (250.0, 2.5),
        (320.0, 3.2),
        (400.0, 4.0),
        (500.0, 5.0),
        (630.0, 6.3),
        (800.0, 8.0),
        (1000.0, 10.0),
    ];
    if effektiv <= 25.0 {
        // Kleine Spannungen: normale Fertigungsregel reicht
        return 0.0;
    }
    TABELLE
        .iter()
        .find(|(u, _)| effektiv <= *u)
        .map_or(effektiv / 100.0, |(_, mm)| *mm)
}

/// Ergebnis: geforderter Abstand und warum.
#[derive(Debug, Clone, PartialEq)]
pub struct Forderung {
    /// Spannung zwischen den Netzen (V)
    pub spannung: u32,
    pub mindestabstand: f64,
    pub verstaerkt: bool,
}

/// Spannung eines Netzes (0 V, wenn nicht eingetragen).
pub fn spannung(platine: &Platine, netz: &str) -> u32 {
    platine.regeln.spannungen.get(netz).copied().unwrap_or(0)
}

/// Mindestabstand zwischen zwei Netzen. `None` = keine Spannung von Belang.
pub fn forderung(platine: &Platine, a: &str, b: &str) -> Option<Forderung> {
    let (ua, ub) = (spannung(platine, a), spannung(platine, b));
    let u = ua.max(ub);
    if u <= KLEINSPANNUNG {
        return None;
    }
    let verstaerkt = ua.min(ub) <= KLEINSPANNUNG;
    let mut mm = strecke(u);
    if verstaerkt {
        mm *= 2.0;
    }
    Some(Forderung {
        spannung: u,
        mindestabstand: mm,
        verstaerkt,
    })
}

/// Größere der beiden Strecken bei `u` Volt.
fn strecke(u: u32) -> f64 {
    luftstrecke(u as f64 * std::f64::consts::SQRT_2).max(kriechstrecke(u as f64))
}

/// Größter Abstand, den `forderung` auf dieser Platine verlangen kann (mm).
pub(crate) fn groesste_forderung(platine: &Platine) -> f64 {
    let volt = platine.regeln.spannungen.values();
    volt.filter(|u| **u > KLEINSPANNUNG)
        .map(|u| 2.0 * strecke(*u)) // verstärkt = doppelt
        .fold(0.0, f64::max)
}

/// Spannung eines Netzes setzen (0 = Eintrag löschen).
pub fn spannung_setzen(platine: &mut Platine, netz: &str, volt: u32) {
    if volt == 0 {
        platine.regeln.spannungen.remove(netz);
    } else {
        platine.regeln.spannungen.insert(netz.to_string(), volt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabellen() {
        assert_eq!(luftstrecke(12.0), 0.1);
        assert_eq!(luftstrecke(325.0), 2.5);
        assert!((luftstrecke(1000.0) - 5.0).abs() < 1e-9);
        assert_eq!(kriechstrecke(12.0), 0.0);
        assert_eq!(kriechstrecke(230.0), 2.5);
        assert_eq!(kriechstrecke(400.0), 4.0);
    }

    #[test]
    fn netz_gegen_kleinspannung_ist_verstaerkt() {
        let mut p = Platine::default();
        spannung_setzen(&mut p, "L", 230);
        spannung_setzen(&mut p, "N", 230);
        spannung_setzen(&mut p, "5V", 5);
        // Netz gegen Kleinspannung: verstärkt, 2 × 2,5 mm
        let f = forderung(&p, "L", "5V").unwrap();
        assert!(f.verstaerkt);
        assert_eq!(f.spannung, 230);
        assert!((f.mindestabstand - 5.0).abs() < 1e-9);
        // L gegen N: Basis-Isolierung 2,5 mm
        let f = forderung(&p, "L", "N").unwrap();
        assert!(!f.verstaerkt);
        assert!((f.mindestabstand - 2.5).abs() < 1e-9);
        // Nur Kleinspannung: nichts
        assert!(forderung(&p, "5V", "GND").is_none());
        spannung_setzen(&mut p, "5V", 0);
        assert!(!p.regeln.spannungen.contains_key("5V"));
    }
}
