// Tests für verbund.rs: Kurzschluss und Schutzleiter über Klemmen und Blätter.

use super::*;
use crate::geometrie::{Laenge, Lage, Punkt};
use crate::modell::{Id, PinDef, SymbolArt, SymbolDef};
use crate::netzliste;
use crate::potenziale::{Art, Farbe, Potenzial};

fn symbol(name: &str, art: SymbolArt, pins: &[(&str, i64)]) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        kennbuchstabe: "X".into(),
        art,
        pins: pins
            .iter()
            .map(|(nummer, y)| PinDef {
                nummer: nummer.to_string(),
                position: Punkt::mm(0, *y),
                ..Default::default()
            })
            .collect(),
        grafik: Vec::new(),
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

/// Leeres Projekt mit Klemme, Unterbrechung und Schalter.
fn projekt() -> (Projekt, Id) {
    let mut p = Projekt::neu("Test");
    for s in [
        symbol("klemme", SymbolArt::Klemme, &[("1", -5), ("2", 5)]),
        symbol("punkt", SymbolArt::Unterbrechung, &[("1", -5)]),
        symbol("schalter", SymbolArt::Schliesser, &[("13", -5), ("14", 5)]),
    ] {
        p.symbol_hinzufuegen(s).unwrap();
    }
    for (name, art) in [
        ("L+", Art::Plus),
        ("1L+", Art::Plus),
        ("2L+", Art::Plus),
        ("L-", Art::Minus),
    ] {
        p.potenzial_anlegen(Potenzial::neu(name, art, Farbe(0, 0, 0)))
            .unwrap();
    }
    let b = p.blatt_anlegen("Blatt 1");
    (p, b)
}

/// Schiene oben (y = 50) und unten (y = 100), dazwischen bei `x` ein Bauteil.
fn strang(p: &mut Projekt, b: Id, x: i64, teil: (&str, &str), oben: &str, unten: Option<&str>) {
    let schiene = |p: &mut Projekt, name: &str, y: i64| {
        let da = p
            .blatt(b)
            .unwrap()
            .schienen
            .iter()
            .any(|s| s.y == Laenge::mm(y));
        if !da {
            p.schiene_setzen(b, name, Laenge::mm(y)).unwrap();
        }
    };
    schiene(p, oben, 50);
    p.bauteil_setzen(b, teil.0, teil.1, Lage::bei(Punkt::mm(x, 75)))
        .unwrap();
    p.leitung_ziehen(b, &[Punkt::mm(x, 50), Punkt::mm(x, 70)])
        .unwrap();
    if let Some(u) = unten {
        schiene(p, u, 100);
        p.leitung_ziehen(b, &[Punkt::mm(x, 80), Punkt::mm(x, 100)])
            .unwrap();
    }
}

#[test]
fn kurzschluss_durch_klemme() {
    let (mut p, b) = projekt();
    strang(&mut p, b, 60, ("klemme", "-X1:1"), "L1", Some("N"));
    let k = pruefen(&p);
    assert_eq!(k.len(), 1, "{k:?}");
    assert!(k[0].kurzschluss);
    assert_eq!(k[0].blatt, Some(1));
    assert!(k[0].text.contains("L1 und N"), "{k:?}");
    assert!(k[0].text.contains("-X1:1"), "{k:?}");
    // Netzliste trennt weiter an der Klemme (für Klemmen- und Kabelplan)
    assert!(netzliste(&p, b).unwrap().kurzschluesse().is_empty());
}

#[test]
fn schalter_ist_kein_kurzschluss() {
    let (mut p, b) = projekt();
    strang(&mut p, b, 60, ("schalter", "-S1"), "L1", Some("N"));
    assert!(pruefen(&p).is_empty());
}

#[test]
fn unterbrechung_an_l1_ist_kein_kurzschluss() {
    let (mut p, b) = projekt();
    strang(&mut p, b, 60, ("punkt", "U1"), "L1", None);
    assert!(pruefen(&p).is_empty(), "{:?}", pruefen(&p));
    let liste = netzliste(&p, b).unwrap();
    assert!(liste.kurzschluesse().is_empty());
    assert_eq!(liste.netze[0].name, "L1");
    assert_eq!(liste.netze[0].unterbrechungen, vec!["U1"]);
}

#[test]
fn kurzschluss_ueber_zwei_blaetter() {
    let (mut p, b1) = projekt();
    let b2 = p.blatt_anlegen("Blatt 2");
    strang(&mut p, b1, 60, ("punkt", "U1"), "L1", None);
    strang(&mut p, b2, 60, ("punkt", "U1"), "N", None);
    let k = pruefen(&p);
    assert_eq!(k.len(), 1, "{k:?}");
    assert!(k[0].kurzschluss && k[0].blatt.is_none());
    assert!(k[0].text.contains("Unterbrechung U1"), "{k:?}");
    assert!(k[0].text.contains("Blatt 1, 2"), "{k:?}");
}

#[test]
fn unterbrechung_mit_potenzial_namen_gehoert_zum_potenzial() {
    let (mut p, b) = projekt();
    // Punkt "L1" an der Schiene N: echter Kurzschluss
    strang(&mut p, b, 60, ("punkt", "L1"), "N", None);
    let k = pruefen(&p);
    assert!(k.len() == 1 && k[0].kurzschluss, "{k:?}");
}

#[test]
fn zweige_und_erdung_sind_nur_warnung() {
    let (mut p, b) = projekt();
    strang(&mut p, b, 60, ("klemme", "-X1:1"), "L+", Some("1L+"));
    let b2 = p.blatt_anlegen("Blatt 2");
    strang(&mut p, b2, 60, ("klemme", "-X1:2"), "L+", Some("2L+"));
    let b3 = p.blatt_anlegen("Blatt 3");
    strang(&mut p, b3, 60, ("klemme", "-X1:3"), "L-", Some("PE"));
    let k = pruefen(&p);
    assert_eq!(k.len(), 2, "{k:?}");
    assert!(k.iter().all(|k| !k.kurzschluss), "{k:?}");
    assert!(k.iter().any(|k| k.text.contains("1L+, 2L+, L+")), "{k:?}");
    assert!(k.iter().any(|k| k.text.contains("PELV")), "{k:?}");
    // Plus gegen Minus bleibt ein Kurzschluss, 12 V gegen 24 V auch
    assert_eq!(verhaeltnis("1L+", "L-"), Verhaeltnis::Kurzschluss);
    assert_eq!(verhaeltnis("12V+", "24V+"), Verhaeltnis::Kurzschluss);
    assert_eq!(verhaeltnis("N", "PE"), Verhaeltnis::Kurzschluss);
}

#[test]
fn schutzleiter_geht_durch_klemmen_aber_nicht_auf_l_minus() {
    let (mut p, b) = projekt();
    strang(&mut p, b, 60, ("klemme", "-X1:1"), "PE", None);
    p.leitung_ziehen(b, &[Punkt::mm(60, 80), Punkt::mm(60, 90)])
        .unwrap();
    // Zweite Klemme verbindet PE mit L- (Erdung): L- ist trotzdem kein Schutzleiter
    strang(&mut p, b, 80, ("klemme", "-X1:2"), "PE", Some("L-"));
    let pe = schutzleiter_netze(&p);
    let liste = netzliste(&p, b).unwrap();
    let hinter = liste.netz_von("-X1:1", "2").unwrap();
    assert!(pe.contains(&(1, hinter.name.clone())), "{pe:?}");
    assert!(pe.contains(&(1, "PE".into())));
    assert!(!pe.contains(&(1, "L-".into())), "{pe:?}");
}

#[test]
fn erzeugter_netzname_ist_nie_doppelt() {
    let (mut p, b) = projekt();
    // Unterbrechung heißt "N1", dazu ein freies Netz
    strang(&mut p, b, 60, ("punkt", "N1"), "L1", None);
    p.leitung_ziehen(b, &[Punkt::mm(200, 20), Punkt::mm(210, 20)])
        .unwrap();
    let liste = netzliste(&p, b).unwrap();
    assert!(
        liste.netze.iter().any(|n| n.name == "N2"),
        "{}",
        liste.als_text()
    );
}
