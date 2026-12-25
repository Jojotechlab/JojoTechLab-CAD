//! Tests für DRC/ERC.

use ecad_core::{Kupferlage, Laenge, Leiterbahn, Platine, Projekt, Punkt, Via};

use crate::drc::{Art, Schwere, pruefen};
use crate::{grundfootprints, luftlinien, uebernehmen};

/// Bastelschaltung auf der Platine (4 Teile, 4 Netze).
fn platine() -> Platine {
    let mut p = Projekt::neu("Test");
    modul_haus::bastel::beispiel_blatt(&mut p).unwrap();
    let bib = |n: &str| grundfootprints().into_iter().find(|f| f.name == n);
    uebernehmen(&mut p, &bib);
    p.platine.unwrap()
}

fn bahn(netz: &str, breite: f64, punkte: Vec<Punkt>) -> Leiterbahn {
    Leiterbahn {
        netz: netz.into(),
        lage: Kupferlage::Oben,
        breite: Laenge::mm_f(breite),
        punkte,
    }
}

fn arten(p: &Platine) -> Vec<Art> {
    pruefen(p).into_iter().map(|b| b.art).collect()
}

#[test]
fn neue_platine_hat_nur_offene_verbindungen() {
    let p = platine();
    let b = pruefen(&p);
    assert_eq!(b.len(), luftlinien(&p).len());
    assert!(
        b.iter()
            .all(|x| x.art == Art::Offen && x.schwere == Schwere::Warnung)
    );
}

#[test]
fn alles_verbunden_ist_sauber() {
    let mut p = platine();
    // Eine korrekte Bahn bringt keinen Fehler
    let l = luftlinien(&p)[0].clone();
    p.bahnen.push(bahn(&l.netz, 0.25, vec![l.von, l.nach]));
    let b = pruefen(&p);
    assert!(b.iter().all(|x| x.schwere == Schwere::Warnung), "{b:?}");
    assert_eq!(b.len(), luftlinien(&p).len());
}

#[test]
fn kurzschluss_und_abstand() {
    let mut p = platine();
    let pads = p.pads();
    let a = pads.iter().find(|x| !x.netz.is_empty()).unwrap();
    let anderes = pads
        .iter()
        .find(|x| !x.netz.is_empty() && x.netz != a.netz)
        .unwrap();
    let (netz, ziel) = (a.netz.to_string(), anderes.position);
    // Bahn fremden Netzes direkt durch das Pad
    p.bahnen.push(bahn(&netz, 0.25, vec![a.position, ziel]));
    let b = pruefen(&p);
    let k = b
        .iter()
        .find(|x| x.art == Art::Kurzschluss)
        .expect("Kurzschluss fehlt");
    assert_eq!(k.schwere, Schwere::Fehler);
    assert!(k.ort.is_some());
    // Fehler stehen vorne
    assert_eq!(b[0].schwere, Schwere::Fehler);
}

#[test]
fn zu_nah_aber_nicht_beruehrt() {
    let mut p = platine();
    let y = Laenge::mm(20);
    p.bahnen.push(bahn(
        "A",
        0.25,
        vec![Punkt::neu(Laenge::mm(5), y), Punkt::neu(Laenge::mm(10), y)],
    ));
    // Kante zu Kante 0,1 mm (Mitte 0,35 mm auseinander)
    let y2 = Laenge(y.0 + Laenge::mm_f(0.35).0);
    p.bahnen.push(bahn(
        "B",
        0.25,
        vec![
            Punkt::neu(Laenge::mm(5), y2),
            Punkt::neu(Laenge::mm(10), y2),
        ],
    ));
    let a = arten(&p);
    assert!(a.contains(&Art::Abstand));
    assert!(!a.contains(&Art::Kurzschluss));
}

#[test]
fn breite_rand_und_via() {
    let mut p = platine();
    let netz = p.netze().keys().next().unwrap().clone();
    // zu schmal und direkt am Rand
    p.bahnen.push(bahn(
        &netz,
        0.1,
        vec![Punkt::mm_f(0.05, 3.0), Punkt::mm_f(0.05, 8.0)],
    ));
    p.vias.push(Via {
        netz: netz.clone(),
        position: Punkt::mm(20, 25),
        durchmesser: Laenge::mm_f(0.5),
        bohrung: Laenge::mm_f(0.2),
    });
    let b = pruefen(&p);
    let zahl = |art| b.iter().filter(|x| x.art == art).count();
    assert_eq!(zahl(Art::Breite), 1);
    assert!(zahl(Art::Rand) >= 1);
    // Bohrung zu klein und Restring 0,15 ist gerade noch ok
    assert_eq!(zahl(Art::Via), 1);
}

#[test]
fn netz_regeln_und_unbekanntes_netz() {
    let mut p = platine();
    let netz = p.netze().keys().next().unwrap().clone();
    p.regeln.breiten.insert(netz.clone(), Laenge::mm(1));
    p.bahnen.push(bahn(
        &netz,
        0.25,
        vec![Punkt::mm(20, 25), Punkt::mm(22, 25)],
    ));
    p.bahnen.push(bahn(
        "Weg",
        0.25,
        vec![Punkt::mm(30, 25), Punkt::mm(32, 25)],
    ));
    let b = pruefen(&p);
    assert!(
        b.iter()
            .any(|x| x.art == Art::Breite && x.schwere == Schwere::Warnung)
    );
    assert!(b.iter().any(|x| x.art == Art::Netz));
}

#[test]
fn netzspannung_braucht_mehr_abstand() {
    let mut p = platine();
    let y = Laenge::mm(20);
    let y2 = Laenge(y.0 + Laenge::mm_f(1.25).0);
    // 1 mm Kante zu Kante: für Kleinspannung ok
    p.bahnen.push(bahn(
        "L",
        0.25,
        vec![Punkt::neu(Laenge::mm(5), y), Punkt::neu(Laenge::mm(10), y)],
    ));
    p.bahnen.push(bahn(
        "5V",
        0.25,
        vec![
            Punkt::neu(Laenge::mm(5), y2),
            Punkt::neu(Laenge::mm(10), y2),
        ],
    ));
    assert!(!arten(&p).contains(&Art::Isolation));
    // L mit 230 V gegen 5 V: verstärkt 5 mm nötig
    crate::isolation::spannung_setzen(&mut p, "L", 230);
    let b = pruefen(&p);
    let f = b
        .iter()
        .find(|x| x.art == Art::Isolation)
        .expect("Isolation fehlt");
    assert_eq!(f.schwere, Schwere::Fehler);
    assert!(f.text.contains("verstärkt"), "{}", f.text);
}
