//! Tests: Drehen und Spiegeln darf nie falsch verbinden.

use super::*;
use crate::netzliste;

fn symbol(name: &str, pins: &[(&str, i64, i64)], grafik: Vec<Form>) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        kennbuchstabe: "K".into(),
        art: SymbolArt::Allgemein,
        pins: pins
            .iter()
            .map(|(nummer, x, y)| PinDef {
                nummer: nummer.to_string(),
                position: Punkt::mm(*x, *y),
                ..Default::default()
            })
            .collect(),
        grafik,
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

fn kontakt() -> SymbolDef {
    let grafik = vec![
        Form::linie_mm(&[(0.0, -5.0), (0.0, -2.5)]),
        Form::linie_mm(&[(0.0, 5.0), (0.0, 2.5), (-2.5, -2.0)]),
    ];
    symbol("kontakt", &[("13", 0, -5), ("14", 0, 5)], grafik)
}

/// Bauteil -K1 bei (100|100), an jedem Pin eine Leitung nach außen (oben/unten,
/// bei Pins an der Seite links/rechts) zu einer Klemme "-X<Nummer>".
fn plan(s: SymbolDef) -> (Projekt, Id, Id) {
    let mut p = Projekt::neu("Test");
    let klemme = symbol("klemme", &[("1", 0, 0)], Vec::new());
    p.symbol_hinzufuegen(klemme).unwrap();
    let (name, pins) = (s.name.clone(), s.pins.clone());
    p.symbol_hinzufuegen(s).unwrap();
    let b = p.blatt_anlegen("1");
    let mitte = Punkt::mm(100, 100);
    let k1 = p.bauteil_setzen(b, &name, "-K1", Lage::bei(mitte)).unwrap();
    for pin in pins {
        let q = pin.position;
        let weg = if q.y.0 == 0 {
            Punkt::neu(Laenge(q.x.0.signum() * 30_000_000), Laenge(0))
        } else {
            Punkt::neu(Laenge(0), Laenge(q.y.0.signum() * 30_000_000))
        };
        let ende = mitte + q + weg;
        let x = format!("-X{}", pin.nummer);
        p.bauteil_setzen(b, "klemme", x, Lage::bei(ende)).unwrap();
        p.leitung_ziehen(b, &[mitte + q, ende]).unwrap();
    }
    (p, b, k1)
}

/// Welcher Anschluss von -K1 hängt an welcher Klemme? Nichts sonst darf dran sein.
fn klemmen_an(p: &Projekt, b: Id) -> Vec<(String, String)> {
    let n = netzliste(p, b).unwrap();
    assert!(n.offene_pins.is_empty(), "{:?}", n.offene_pins);
    let mut v: Vec<_> = n
        .netze
        .iter()
        .map(|n| {
            let namen: Vec<_> = n.anschluesse.iter().map(|a| a.to_string()).collect();
            assert_eq!(namen.len(), 2, "falsch verbunden: {namen:?}");
            (
                namen[0].replace("-K1:", ""),
                namen[1].replace("-X", "").replace(":1", ""),
            )
        })
        .collect();
    v.sort();
    v
}

/// Alle Strecken senkrecht oder waagerecht, keine quer durch das Symbol.
fn wege_ok(p: &Projekt, b: Id) {
    for l in &p.blatt(b).unwrap().leitungen {
        for (a, z) in l.strecken() {
            assert!(a.x == z.x || a.y == z.y, "schräg: {:?}", l.punkte);
            let m = Punkt::mm(100, 100);
            let quer = crate::geometrie::auf_strecke(m, a, z);
            assert!(!quer, "durch das Symbol: {:?}", l.punkte);
        }
    }
}

#[test]
fn spiegeln_so_wie_man_es_sieht() {
    let pin = Punkt::mm(7, 3);
    for gespiegelt in [false, true] {
        let mut lage = Lage::bei(Punkt::mm(100, 50));
        lage.gespiegelt = gespiegelt;
        for _ in 0..4 {
            lage.drehung = lage.drehung.weiter();
            let vorher = lage.anwenden(pin) - lage.position;
            for seitlich in [true, false] {
                let mut neu = lage;
                neu.spiegeln(seitlich);
                let jetzt = neu.anwenden(pin) - neu.position;
                let soll = if seitlich {
                    Punkt::neu(-vorher.x, vorher.y)
                } else {
                    Punkt::neu(vorher.x, -vorher.y)
                };
                assert_eq!(jetzt, soll, "{lage:?} seitlich: {seitlich}");
                neu.spiegeln(seitlich);
                assert_eq!(neu, lage, "zweimal = wie vorher");
            }
        }
    }
}

#[test]
fn kontakt_spiegeln_laesst_leitungen_liegen() {
    let (mut p, b, k1) = plan(kontakt());
    let leitungen = p.blatt(b).unwrap().leitungen.clone();
    // Seitlich: Anschlüsse bleiben, wo sie sind
    assert_eq!(p.bauteil_spiegeln(k1, true), Ok(vec![]));
    assert!(p.bauteil_nach_id(k1).unwrap().lage.gespiegelt);
    assert_eq!(p.blatt(b).unwrap().leitungen, leitungen);
    // Oben/unten: Anschlüsse tauschen, das wird gemeldet
    let getauscht = p.bauteil_spiegeln(k1, false).unwrap();
    let paar = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(getauscht, [paar("13", "14"), paar("14", "13")]);
    assert_eq!(p.blatt(b).unwrap().leitungen, leitungen);
    assert_eq!(klemmen_an(&p, b), [paar("13", "14"), paar("14", "13")]);
}

#[test]
fn zweimal_drehen_ueberbrueckt_nichts() {
    let (mut p, b, k1) = plan(kontakt());
    let start = p.clone();
    let gerade = klemmen_an(&p, b);
    // 90°: Leitungen gehen außen herum mit
    assert_eq!(p.bauteil_drehen(k1), Ok(vec![]));
    assert_eq!(klemmen_an(&p, b), gerade);
    wege_ok(&p, b);
    // 180°: Früher lief hier eine Leitung über den ganzen Kontakt
    assert_eq!(p.bauteil_drehen(k1).unwrap().len(), 2);
    assert_ne!(klemmen_an(&p, b), gerade);
    let leitungen = &start.blatt(b).unwrap().leitungen;
    assert_eq!(&p.blatt(b).unwrap().leitungen, leitungen);
    // 270° und wieder 0°
    p.bauteil_drehen(k1).unwrap();
    wege_ok(&p, b);
    p.bauteil_drehen(k1).unwrap();
    assert_eq!(p, start);
}

#[test]
fn drei_pole_bleiben_getrennt() {
    let pins = [
        ("1", -10, -5),
        ("2", -10, 5),
        ("3", 0, -5),
        ("4", 0, 5),
        ("5", 10, -5),
        ("6", 10, 5),
    ];
    let grafik = [-10.0, 0.0, 10.0]
        .into_iter()
        .map(|x| Form::linie_mm(&[(x, -5.0), (x, 5.0)]))
        .collect();
    let (start, b, k1) = plan(symbol("schuetz", &pins, grafik));
    let mut p = start.clone();
    let getauscht = p.bauteil_spiegeln(k1, true).unwrap();
    let paare: Vec<String> = getauscht.iter().map(|(a, b)| format!("{a}{b}")).collect();
    assert_eq!(paare, ["15", "26", "51", "62"], "3 und 4 bleiben");
    assert_eq!(getauscht_text(&getauscht), "1/5, 2/6");
    assert_eq!(p.blatt(b).unwrap().leitungen, start.blaetter[0].leitungen);
    // Drehen: klappt richtig oder gar nicht, nie falsch
    let mut p = start.clone();
    for _ in 0..4 {
        let vorher = p.clone();
        match p.bauteil_drehen(k1) {
            Ok(_) => assert_eq!(klemmen_an(&p, b).len(), 6),
            Err(e) => {
                assert_eq!(e, Fehler::LeitungImWeg("-K1".into()));
                assert_eq!(p, vorher);
            }
        }
    }
}

#[test]
fn transistor_leitung_geht_aussen_herum() {
    let grafik = vec![Form::kreis_mm((0.0, 0.0), 4.0)];
    let pins = [("B", -8, 0), ("C", 3, -8), ("E", 3, 8)];
    let (mut p, b, k1) = plan(symbol("transistor", &pins, grafik));
    let vorher = klemmen_an(&p, b);
    assert_eq!(p.bauteil_spiegeln(k1, true), Ok(vec![]));
    assert_eq!(klemmen_an(&p, b), vorher);
    wege_ok(&p, b);
}

#[test]
fn ohne_leitung_dreht_es_frei() {
    let (mut p, b, _) = plan(kontakt());
    let lage = Lage::bei(Punkt::mm(150, 100));
    let k2 = p.bauteil_setzen(b, "kontakt", "-K2", lage).unwrap();
    // Fremde Leitung genau dort, wo der Anschluss nach dem Drehen liegt
    let ende = Punkt::mm(145, 100);
    p.leitung_ziehen(b, &[ende - Punkt::mm(0, 30), ende])
        .unwrap();
    assert_eq!(p.bauteil_drehen(k2), Ok(vec![]));
    let n = netzliste(&p, b).unwrap();
    assert!(n.netz_von("-K2", "13").is_some());
}

#[test]
fn abzweig_bleibt_verbunden() {
    let (mut p, b, k1) = plan(kontakt());
    // Abzweig 5 mm unter dem Kontakt zu einer weiteren Klemme
    let punkt = Punkt::mm(100, 110);
    let lage = Lage::bei(punkt + Punkt::mm(20, 0));
    p.bauteil_setzen(b, "klemme", "-X99", lage).unwrap();
    p.leitung_ziehen(b, &[punkt, lage.position]).unwrap();
    let vorher = p.verbindungen(b);
    p.bauteil_drehen(k1).unwrap();
    assert_eq!(p.verbindungen(b), vorher);
}
