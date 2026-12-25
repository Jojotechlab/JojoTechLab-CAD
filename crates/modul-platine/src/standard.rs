//! Standard-Footprints für Symbole ohne Angabe im Artikel.
//!
//! Nur ein Vorschlag, damit die Übernahme sofort etwas zeigt.
//! Teile außerhalb der Platine (Batterie, Taster, Motor, Lautsprecher) bekommen
//! eine Stiftleiste als Anschluss.

/// Symbolname → Name des Standard-Footprints.
const LISTE: [(&str, &str); 11] = [
    ("widerstand", "R-axial-RM10.16"),
    ("kondensator", "C-Scheibe-RM5.08"),
    ("elko", "Elko-D5-RM2.0"),
    ("diode", "Diode-DO41"),
    ("led", "LED-5mm"),
    ("transistor_npn", "TO-92"),
    ("transistor_pnp", "TO-92"),
    ("batterie", "Stiftleiste-1x02"),
    ("lautsprecher", "Stiftleiste-1x02"),
    ("gleichstrommotor", "Stiftleiste-1x02"),
    ("taster", "Stiftleiste-1x02"),
];

/// Standard-Footprint für ein Symbol, wenn es einen gibt.
pub fn standard_footprint(symbol: &str) -> Option<&'static str> {
    LISTE.iter().find(|(s, _)| *s == symbol).map(|(_, f)| *f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_standard_footprints_gibt_es() {
        let namen: Vec<String> = crate::grundfootprints()
            .into_iter()
            .map(|f| f.name)
            .collect();
        for (_, fp) in LISTE {
            assert!(namen.iter().any(|n| n == fp), "{fp} fehlt");
        }
        assert_eq!(standard_footprint("led"), Some("LED-5mm"));
        assert_eq!(standard_footprint("schuetz"), None);
    }
}
