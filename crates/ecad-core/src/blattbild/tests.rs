// Tests für das Blattbild.

use super::*;

fn texte(b: &Blattbild) -> Vec<&str> {
    b.elemente
        .iter()
        .filter_map(|e| match e {
            Element::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn leeres_a4_blatt_hat_rahmen_und_schriftfeld() {
    let mut p = Projekt::neu("Test");
    p.schriftfeld.titel = "Mein Plan".into();
    p.schriftfeld.sachnummer = "Blatt {blatt} von {blaetter}".into();
    let b = p.blatt_anlegen("Eins");
    let bild = blattbild(&p, b, "21.12.2026", &|_| false).unwrap();
    // A4 quer
    assert_eq!((bild.breite_mm, bild.hoehe_mm), (297.0, 210.0));
    let t = texte(&bild);
    // Spalten 1–8, Zeilen A–F
    for s in ["1", "8", "A", "F"] {
        assert!(t.contains(&s), "{s} fehlt: {t:?}");
    }
    assert!(!t.contains(&"9") && !t.contains(&"G"), "{t:?}");
    // Schriftfeld mit ersetzten Variablen
    assert!(t.contains(&"Mein Plan"), "{t:?}");
    assert!(t.contains(&"Blatt 1 von 1"), "{t:?}");
}

#[test]
fn alle_elemente_liegen_auf_dem_papier() {
    let mut p = Projekt::neu("Test");
    let b = p.blatt_anlegen("Eins");
    p.schienen_satz_standard(b, crate::SchienenSatz::Drehstrom)
        .unwrap();
    let bild = blattbild(&p, b, "", &|_| false).unwrap();
    let drin = |(x, y): (f64, f64)| {
        (0.0..=bild.breite_mm).contains(&x) && (0.0..=bild.hoehe_mm).contains(&y)
    };
    for e in &bild.elemente {
        match e {
            Element::Linie { punkte, .. } => assert!(punkte.iter().all(|p| drin(*p)), "{e:?}"),
            Element::Kreis { mitte, .. } => assert!(drin(*mitte)),
            Element::Text { position, .. } | Element::Bild { position, .. } => {
                assert!(drin(*position))
            }
        }
    }
    // Schienen L1 … PE sind dabei
    assert!(texte(&bild).contains(&"PE"));
}

#[test]
fn alle_blaetter_in_reihenfolge() {
    let mut p = Projekt::neu("Test");
    p.blatt_anlegen("Eins");
    p.blatt_anlegen("Zwei");
    let namen: Vec<String> = alle_blattbilder(&p, "", &|_| false)
        .into_iter()
        .map(|b| b.name)
        .collect();
    assert_eq!(namen, ["Eins", "Zwei"]);
}
