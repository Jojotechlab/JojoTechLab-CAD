//! Tests für den KiCad-Export: Datei ist gültiger S-Ausdruck mit allen Teilen.

use ecad_core::{Kupferlage, Laenge, Leiterbahn, Platine, Projekt, Punkt, Via};
use ecad_io::sexpr::lesen;

use crate::{grundfootprints, platzieren, uebernehmen};

/// Export ohne Werte aus dem Schaltplan
fn kicad_pcb(pl: &Platine) -> String {
    crate::kicad_pcb::kicad_pcb(&Projekt::neu("Test"), pl)
}

fn projekt() -> Projekt {
    let mut p = Projekt::neu("Test");
    modul_haus::bastel::beispiel_blatt(&mut p).unwrap();
    let bib = |n: &str| grundfootprints().into_iter().find(|f| f.name == n);
    uebernehmen(&mut p, &bib);
    p
}

fn platine() -> Platine {
    let mut pl = projekt().platine.unwrap();
    let netz = pl.netze().into_keys().next().unwrap();
    pl.bahnen.push(Leiterbahn {
        netz: netz.clone(),
        lage: Kupferlage::Unten,
        breite: Laenge::mm_f(0.4),
        punkte: vec![Punkt::mm(5, 5), Punkt::mm(10, 5), Punkt::mm(10, 9)],
    });
    pl.vias.push(Via {
        netz,
        position: Punkt::mm(10, 9),
        durchmesser: Laenge::mm_f(0.8),
        bohrung: Laenge::mm_f(0.4),
    });
    pl
}

#[test]
fn datei_ist_lesbar_und_vollstaendig() {
    let pl = platine();
    let t = kicad_pcb(&pl);
    let k = lesen(&t).expect("kein gültiger S-Ausdruck");
    assert_eq!(k.name(), Some("kicad_pcb"));
    assert_eq!(k.alle("footprint").count(), pl.teile.len());
    // Netz 0 + alle Netze
    assert_eq!(k.alle("net").count(), pl.netze().len() + 1);
    // Bahn mit 3 Punkten = 2 Segmente, unten
    let seg: Vec<_> = k.alle("segment").collect();
    assert_eq!(seg.len(), 2);
    assert_eq!(seg[0].kind("layer").and_then(|l| l.text(0)), Some("B.Cu"));
    assert_eq!(k.alle("via").count(), 1);
    assert!(k.kind("gr_rect").is_some());
}

#[test]
fn pads_haben_netze_und_bohrungen() {
    let pl = platine();
    let k = lesen(&kicad_pcb(&pl)).unwrap();
    let pads: Vec<_> = k.alle("footprint").flat_map(|f| f.alle("pad")).collect();
    let anzahl: usize = pl.pads().len();
    assert_eq!(pads.len(), anzahl);
    // Bastelschaltung: alles THT mit Bohrung und Netz
    for p in &pads {
        assert_eq!(p.text(1), Some("thru_hole"));
        assert!(p.kind("drill").is_some());
        let n = p.kind("net").unwrap();
        assert!(n.zahl(0).unwrap() > 0.0);
    }
}

#[test]
fn gedrehtes_teil_tauscht_pad_masse() {
    let mut pl = platine();
    // R1 (axial, Pads waagerecht) um 90° drehen: Pads liegen dann senkrecht
    let i = platzieren::index_von(&pl, "-R1").unwrap();
    let vorher = lesen(&kicad_pcb(&pl)).unwrap();
    platzieren::drehen(&mut pl, i);
    let nachher = lesen(&kicad_pcb(&pl)).unwrap();
    let pad1 = |k: &ecad_io::sexpr::Knoten| {
        let f = k
            .alle("footprint")
            .find(|f| f.alle("fp_text").any(|t| t.text(1) == Some("-R1")));
        let at = f.unwrap().alle("pad").next().unwrap().kind("at").unwrap();
        (at.zahl(0).unwrap(), at.zahl(1).unwrap())
    };
    let (a, b) = (pad1(&vorher), pad1(&nachher));
    // Waagerechter Abstand wird senkrecht
    assert!(a.1.abs() < 1e-6 && a.0.abs() > 1.0, "{a:?}");
    assert!(b.0.abs() < 1e-6 && b.1.abs() > 1.0, "{b:?}");
}

#[test]
fn texte_werden_geschuetzt() {
    let mut pl = platine();
    pl.teile[0].kennzeichen = "-R\"1".into();
    assert!(lesen(&kicad_pcb(&pl)).is_ok());
}

#[test]
fn wert_aus_dem_schaltplan_steht_am_footprint() {
    let mut p = projekt();
    p.geraet_wert_setzen("-R1", "4k7").unwrap();
    let t = crate::kicad_pcb::kicad_pcb(&p, p.platine.as_ref().unwrap());
    let k = lesen(&t).unwrap();
    let wert = |bmk: &str| {
        let hat = |t: &ecad_io::sexpr::Knoten| t.text(1) == Some(bmk);
        let f = k.alle("footprint").find(|f| f.alle("fp_text").any(hat));
        let mut texte = f.unwrap().alle("fp_text");
        let v = texte.find(|t| t.text(0) == Some("value")).unwrap();
        v.text(1).unwrap().to_string()
    };
    assert_eq!(wert("-R1"), "4k7");
    assert_ne!(wert("-P1"), "4k7", "ohne Wert: Name des Footprints");
}
