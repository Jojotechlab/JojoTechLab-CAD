//! Tests: Leiterbahnen verbinden, Luftlinien verschwinden, Kurzschluss.

use ecad_core::{Kupferlage, Laenge, Leiterbahn, Platine, Projekt, Punkt, Via};

use crate::kupfer::{kupfer, winkel45};
use crate::{grundfootprints, luftlinien, uebernehmen};

/// Bastelschaltung auf der Platine (4 Teile, 4 Netze, alles oben/THT).
fn platine() -> Platine {
    let mut p = Projekt::neu("Test");
    modul_haus::bastel::beispiel_blatt(&mut p).unwrap();
    let bib = |n: &str| grundfootprints().into_iter().find(|f| f.name == n);
    uebernehmen(&mut p, &bib);
    p.platine.unwrap()
}

/// Leiterbahn zwischen zwei Luftlinien-Enden.
fn bahn(netz: &str, lage: Kupferlage, punkte: Vec<Punkt>) -> Leiterbahn {
    Leiterbahn {
        netz: netz.into(),
        lage,
        breite: Laenge::mm_f(0.25),
        punkte,
    }
}

#[test]
fn bahn_ersetzt_luftlinie() {
    let mut p = platine();
    let vorher = luftlinien(&p);
    assert_eq!(vorher.len(), 4);
    let l = &vorher[0];
    p.bahnen
        .push(bahn(&l.netz, Kupferlage::Oben, vec![l.von, l.nach]));
    let nachher = luftlinien(&p);
    assert_eq!(nachher.len(), 3);
    assert!(!nachher.iter().any(|x| x.netz == l.netz));
    assert!(kupfer(&p).kurzschluesse.is_empty());
}

#[test]
fn unterseite_und_via() {
    let mut p = platine();
    let l = luftlinien(&p)[1].clone();
    // Hälfte oben, Via, Hälfte unten
    let mitte = Punkt::neu(l.von.x, l.nach.y);
    p.bahnen
        .push(bahn(&l.netz, Kupferlage::Oben, vec![l.von, mitte]));
    p.bahnen
        .push(bahn(&l.netz, Kupferlage::Unten, vec![mitte, l.nach]));
    // Ohne Via: Lagen nicht verbunden → Luftlinie bleibt
    assert!(luftlinien(&p).iter().any(|x| x.netz == l.netz));
    p.vias.push(Via {
        netz: l.netz.clone(),
        position: mitte,
        durchmesser: Laenge::mm_f(0.8),
        bohrung: Laenge::mm_f(0.4),
    });
    assert!(!luftlinien(&p).iter().any(|x| x.netz == l.netz));
}

#[test]
fn kurzschluss_wird_gefunden() {
    let mut p = platine();
    let ls = luftlinien(&p);
    // Bahn vom Pad des einen Netzes zum Pad eines anderen Netzes
    let (a, b) = (&ls[0], &ls[1]);
    p.bahnen
        .push(bahn(&a.netz, Kupferlage::Oben, vec![a.von, b.von]));
    let k = kupfer(&p);
    assert_eq!(k.kurzschluesse.len(), 1);
    assert!(k.kurzschluesse[0].contains(&a.netz));
    assert!(k.kurzschluesse[0].contains(&b.netz));
}

#[test]
fn winkel_rastet_ein() {
    let o = Punkt::mm(0, 0);
    assert_eq!(winkel45(o, Punkt::mm(10, 2)), Punkt::mm(10, 0));
    assert_eq!(winkel45(o, Punkt::mm(1, -9)), Punkt::mm(0, -9));
    assert_eq!(winkel45(o, Punkt::mm(4, 6)), Punkt::mm(5, 5));
    assert_eq!(winkel45(o, Punkt::mm(-6, 4)), Punkt::mm(-5, 5));
}

#[test]
fn flaeche_verbindet_nur_eigenes_netz() {
    use ecad_core::Kupferflaeche;
    let mut p = platine();
    let netz = luftlinien(&p)[0].netz.clone();
    let vorher = luftlinien(&p).len();
    // Fläche über die ganze Platine, oben, mit dem Netz der ersten Luftlinie
    p.flaechen.push(Kupferflaeche {
        netz: netz.clone(),
        lage: Kupferlage::Oben,
        ecken: p.umriss,
    });
    let k = kupfer(&p);
    assert!(k.kurzschluesse.is_empty(), "{:?}", k.kurzschluesse);
    let nachher = luftlinien(&p);
    assert_eq!(nachher.len(), vorher - 1);
    assert!(!nachher.iter().any(|l| l.netz == netz));
}
