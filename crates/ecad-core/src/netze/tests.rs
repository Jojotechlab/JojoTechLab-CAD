// Tests für netze.rs (ausgelagert, unverändert).

use super::*;
use crate::geometrie::{Drehung, Laenge, Lage, Punkt};
use crate::modell::tests::schalter_lampe;

fn a(k: &str, p: &str) -> Anschluss {
    Anschluss {
        kennzeichen: k.into(),
        pin: p.into(),
    }
}

#[test]
fn schalter_mit_lampe_verbunden() {
    let (p, blatt) = schalter_lampe();
    let liste = netzliste(&p, blatt).unwrap();
    assert_eq!(liste.netze.len(), 1);
    assert_eq!(
        liste.netze[0].anschluesse,
        vec![a("-E1", "X1"), a("-S1", "14")]
    );
    assert_eq!(liste.offene_pins, vec![a("-E1", "X2"), a("-S1", "13")]);
    assert_eq!(
        liste.als_text(),
        "N1: -E1:X1, -S1:14\noffen: -E1:X2, -S1:13\n"
    );
}

#[test]
fn t_abzweig_verbindet_kreuzung_nicht() {
    let (mut p, blatt) = schalter_lampe();
    // Senkrechte Leitung endet mitten auf der Leitung -S1 → -E1: T-Abzweig.
    p.leitung_ziehen(blatt, &[Punkt::mm(35, 20), Punkt::mm(35, 40)])
        .unwrap();
    // Diese Leitung kreuzt nur: keine Verbindung.
    p.leitung_ziehen(blatt, &[Punkt::mm(30, 10), Punkt::mm(30, 30)])
        .unwrap();
    let liste = netzliste(&p, blatt).unwrap();
    let n1 = liste.netz_von("-S1", "14").unwrap();
    assert_eq!(n1.leitungen.len(), 2);
    assert_eq!(liste.netze.len(), 2); // N1 + loses Leitungsstück
    assert!(liste.netze[1].anschluesse.is_empty());
}

#[test]
fn ueber_mehrere_leitungen_und_ecken() {
    let (mut p, blatt) = schalter_lampe();
    // -S1:13 (15,20) über eine Ecke zu -E1:X2 (55,20)
    p.leitung_ziehen(
        blatt,
        &[Punkt::mm(15, 20), Punkt::mm(15, 40), Punkt::mm(40, 40)],
    )
    .unwrap();
    p.leitung_ziehen(
        blatt,
        &[Punkt::mm(40, 40), Punkt::mm(55, 40), Punkt::mm(55, 20)],
    )
    .unwrap();
    let liste = netzliste(&p, blatt).unwrap();
    assert_eq!(liste.netze.len(), 2);
    assert!(liste.offene_pins.is_empty());
    assert_eq!(
        liste.netz_von("-S1", "13").unwrap().anschluesse,
        vec![a("-E1", "X2"), a("-S1", "13")]
    );
}

#[test]
fn pin_an_pin_und_gedreht() {
    let (mut p, blatt) = schalter_lampe();
    // -E2 um 90° gedreht, so gelegt, dass X2 genau auf -S1:13 (15,20) liegt.
    let mut lage = Lage::bei(Punkt::mm(15, 25));
    lage.drehung = Drehung::Grad90; // X2 (5,0) → (0,-5) → (15,20)
    p.bauteil_setzen(blatt, "lampe", "-E2", lage).unwrap();
    let liste = netzliste(&p, blatt).unwrap();
    assert_eq!(
        liste.netz_von("-S1", "13").unwrap().anschluesse,
        vec![a("-E2", "X2"), a("-S1", "13")]
    );
}

#[test]
fn unbekanntes_blatt() {
    let (p, _) = schalter_lampe();
    assert!(netzliste(&p, Id(999)).is_none());
}

#[test]
fn viele_leitungen_in_einer_kette() {
    // 500 Leitungsstücke hintereinander = ein Netz.
    let (mut p, blatt) = schalter_lampe();
    for i in 0..500 {
        p.leitung_ziehen(blatt, &[Punkt::mm(0, 100 + i), Punkt::mm(0, 101 + i)])
            .unwrap();
    }
    let liste = netzliste(&p, blatt).unwrap();
    assert_eq!(liste.netze.len(), 2);
    assert_eq!(liste.netze[1].leitungen.len(), 500);
}

/// Schalter/Lampe mit L1 oben (y=50) und N unten (y=80).
fn mit_schienen() -> (Projekt, Id) {
    let (mut p, blatt) = schalter_lampe();
    p.schiene_setzen(blatt, "L1", Laenge::mm(50)).unwrap();
    p.schiene_setzen(blatt, "N", Laenge::mm(80)).unwrap();
    // -S1:13 runter auf L1, -E1:X2 runter auf N (kreuzt L1 nur)
    // (Zeichenbereich beginnt erst bei x = 17,5 mm, darum der Knick)
    p.leitung_ziehen(
        blatt,
        &[
            Punkt::mm(15, 20),
            Punkt::mm(15, 35),
            Punkt::mm(20, 35),
            Punkt::mm(20, 50),
        ],
    )
    .unwrap();
    p.leitung_ziehen(blatt, &[Punkt::mm(55, 20), Punkt::mm(55, 80)])
        .unwrap();
    (p, blatt)
}

#[test]
fn leitung_auf_schiene_bekommt_potenzial() {
    let (p, blatt) = mit_schienen();
    let liste = netzliste(&p, blatt).unwrap();
    assert!(liste.offene_pins.is_empty());
    assert_eq!(liste.netz_von("-S1", "13").unwrap().name, "L1");
    assert_eq!(liste.netz_von("-E1", "X2").unwrap().name, "N");
    // Kreuzung mit L1 verbindet nicht
    assert_eq!(liste.netz_von("-E1", "X2").unwrap().potenziale, vec!["N"]);
    assert_eq!(liste.netz_von("-S1", "14").unwrap().name, "N1");
    assert!(liste.kurzschluesse().is_empty());
    assert_eq!(
        liste.als_text(),
        "N1: -E1:X1, -S1:14\nN: -E1:X2\nL1: -S1:13\n"
    );
}

#[test]
fn pin_direkt_auf_schiene() {
    let (mut p, blatt) = schalter_lampe();
    p.schiene_setzen(blatt, "PE", Laenge::mm(20)).unwrap();
    let liste = netzliste(&p, blatt).unwrap();
    // Pins auf y=20 im Zeichenbereich → im PE-Netz.
    // -S1:13 liegt bei x=15 links vom Zeichenbereich → nicht auf der Schiene.
    assert_eq!(liste.netze.len(), 1);
    assert_eq!(liste.netze[0].name, "PE");
    assert_eq!(liste.netze[0].anschluesse.len(), 3);
    assert_eq!(liste.offene_pins, vec![a("-S1", "13")]);
}

#[test]
fn schiene_ohne_anschluss_ist_kein_netz() {
    let (mut p, blatt) = schalter_lampe();
    p.schiene_setzen(blatt, "L2", Laenge::mm(100)).unwrap();
    let liste = netzliste(&p, blatt).unwrap();
    assert_eq!(liste.netze.len(), 1);
    assert!(liste.netz_von_potenzial("L2").is_none());
}

#[test]
fn kurzschluss_wird_erkannt() {
    let (mut p, blatt) = mit_schienen();
    // Brücke von L1 nach N: Kurzschluss!
    p.leitung_ziehen(blatt, &[Punkt::mm(100, 50), Punkt::mm(100, 80)])
        .unwrap();
    let liste = netzliste(&p, blatt).unwrap();
    let k = liste.kurzschluesse();
    assert_eq!(k.len(), 1);
    assert_eq!(k[0].potenziale, vec!["L1", "N"]);
    assert!(liste.als_text().contains("KURZSCHLUSS"));
}

#[test]
fn zwei_schienen_gleiches_potenzial_sind_verbunden() {
    let (mut p, blatt) = mit_schienen();
    // zweite L1-Schiene, E1:X1 dort angeschlossen
    p.schiene_setzen(blatt, "L1", Laenge::mm(10)).unwrap();
    p.leitung_ziehen(blatt, &[Punkt::mm(45, 20), Punkt::mm(45, 10)])
        .unwrap();
    let liste = netzliste(&p, blatt).unwrap();
    let l1 = liste.netz_von_potenzial("L1").unwrap();
    assert!(l1.anschluesse.contains(&a("-S1", "13")));
    assert!(l1.anschluesse.contains(&a("-E1", "X1")));
    assert_eq!(l1.schienen.len(), 2);
}

#[test]
fn potenzial_ueber_blaetter() {
    let (mut p, _) = mit_schienen();
    let b2 = p.blatt_anlegen("Blatt 2");
    p.schiene_setzen(b2, "L1", Laenge::mm(50)).unwrap();
    p.bauteil_setzen(b2, "lampe", "-E2", Lage::bei(Punkt::mm(50, 100)))
        .unwrap();
    p.leitung_ziehen(b2, &[Punkt::mm(45, 100), Punkt::mm(45, 50)])
        .unwrap();
    let alle = potenzial_anschluesse(&p);
    assert_eq!(alle["L1"], vec![(1, a("-S1", "13")), (2, a("-E2", "X1"))]);
    assert_eq!(alle["N"], vec![(1, a("-E1", "X2"))]);
    assert!(!alle.contains_key("PE"));
}

#[test]
fn freie_seite_am_wechsler_ist_in_ordnung() {
    let (mut p, blatt) = schalter_lampe();
    let mut s = p.symbole["lampe"].clone();
    (s.name, s.art) = ("wechsler".into(), SymbolArt::Wechsler);
    let pin = |nummer: &str, x: i64, y: i64| crate::PinDef {
        nummer: nummer.into(),
        position: Punkt::mm(x, y),
        ..Default::default()
    };
    s.pins = vec![pin("11", 0, 5), pin("12", -5, -5), pin("14", 0, -5)];
    p.symbol_hinzufuegen(s).unwrap();
    p.bauteil_setzen(blatt, "wechsler", "-K1", Lage::bei(Punkt::mm(80, 60)))
        .unwrap();
    let mut leitung = |x: i64, von: i64, bis: i64| {
        p.leitung_ziehen(blatt, &[Punkt::mm(x, von), Punkt::mm(x, bis)])
            .unwrap();
        let n = netzliste(&p, blatt).unwrap();
        let am_relais = |liste: &[Anschluss]| {
            let teile = liste.iter().filter(|a| a.kennzeichen == "-K1");
            teile.map(|a| a.pin.clone()).collect::<Vec<_>>()
        };
        (am_relais(&n.offene_pins), am_relais(&n.ungenutzt))
    };
    // Nur 11 angeschlossen: 12 und 14 fehlen noch
    assert_eq!(
        leitung(80, 65, 75),
        (vec!["12".into(), "14".into()], vec![])
    );
    // 11 und 14 benutzt: 12 darf frei bleiben
    assert_eq!(leitung(80, 55, 45), (vec![], vec!["12".to_string()]));
    assert_eq!(leitung(75, 55, 45), (vec![], vec![]));
}

#[test]
fn anschluss_der_offen_bleiben_darf() {
    let (mut p, blatt) = schalter_lampe();
    let lampe = p.symbole.get_mut("lampe").unwrap();
    lampe.pins.iter_mut().for_each(|p| p.darf_offen = true);
    let liste = netzliste(&p, blatt).unwrap();
    assert_eq!(liste.offene_pins, vec![a("-S1", "13")]);
    assert_eq!(liste.ungenutzt, vec![a("-E1", "X2")]);
}

#[test]
fn unterbrechung_ohne_anschluss_verbindet_nichts() {
    let (mut p, blatt) = schalter_lampe();
    let vorher = netzliste(&p, blatt).unwrap();
    let mut s = p.symbole["lampe"].clone();
    (s.name, s.art) = ("pfeil".into(), SymbolArt::Unterbrechung);
    s.pins.clear();
    p.symbol_hinzufuegen(s).unwrap();
    let ort = Lage::bei(Punkt::mm(150, 60));
    p.bauteil_setzen(blatt, "pfeil", "L1", ort).unwrap();
    assert_eq!(netzliste(&p, blatt).unwrap().netze, vorher.netze);
}
