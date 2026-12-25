//! Strom und Bahnbreite: grobe Abschätzung nach der bekannten
//! Näherungsformel aus IPC-2221 (I = k · ΔT^0,44 · A^0,725, A in mil²).
//!
//! Nur ein Richtwert! Kupferdicke, Umgebung, Nachbarbahnen und Norm
//! entscheiden. Bei Netzspannung oder hohen Strömen immer eine
//! Elektrofachkraft prüfen lassen.

/// Standard-Kupferdicke 35 µm (1 oz).
pub const KUPFER_UM: f64 = 35.0;
/// Erlaubte Erwärmung in Kelvin für die Anzeige.
pub const ERWAERMUNG_K: f64 = 10.0;

/// mm → mil (1 mil = 0,0254 mm).
fn mil(mm: f64) -> f64 {
    mm / 0.0254
}

/// Faktor k: Außenlage 0,048, Innenlage 0,024.
fn faktor(aussen: bool) -> f64 {
    if aussen { 0.048 } else { 0.024 }
}

/// Höchster Strom in A für eine Bahn (Breite in mm, Kupfer in µm).
pub fn strom_max(breite_mm: f64, kupfer_um: f64, erwaermung_k: f64, aussen: bool) -> f64 {
    let flaeche = mil(breite_mm) * mil(kupfer_um / 1000.0);
    faktor(aussen) * erwaermung_k.powf(0.44) * flaeche.powf(0.725)
}

/// Kleinste Bahnbreite in mm für einen Strom in A.
pub fn breite_fuer_strom(strom_a: f64, kupfer_um: f64, erwaermung_k: f64, aussen: bool) -> f64 {
    let flaeche = (strom_a / (faktor(aussen) * erwaermung_k.powf(0.44))).powf(1.0 / 0.725);
    flaeche / mil(kupfer_um / 1000.0) * 0.0254
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typische_werte() {
        // 0,25 mm außen, 35 µm, 10 K: knapp 1 A
        let i = strom_max(0.25, KUPFER_UM, ERWAERMUNG_K, true);
        assert!((0.8..1.0).contains(&i), "{i}");
        // Innenlage trägt weniger
        assert!(strom_max(0.25, KUPFER_UM, ERWAERMUNG_K, false) < i);
        // Breiter = mehr Strom
        assert!(strom_max(1.0, KUPFER_UM, ERWAERMUNG_K, true) > 2.0 * i);
    }

    #[test]
    fn umkehrung_passt() {
        let b = breite_fuer_strom(2.0, KUPFER_UM, ERWAERMUNG_K, true);
        let i = strom_max(b, KUPFER_UM, ERWAERMUNG_K, true);
        assert!((i - 2.0).abs() < 1e-6);
    }
}
