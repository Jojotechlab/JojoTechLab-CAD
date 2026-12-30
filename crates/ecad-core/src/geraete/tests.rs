use super::*;
use crate::geometrie::Lage;
use crate::modell::{Fehler, PinDef, SymbolDef};

fn symbol(name: &str, art: SymbolArt, pins: &[(&str, i64, i64)]) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        kennbuchstabe: "K".into(),
        art,
        pins: pins
            .iter()
            .map(|(n, x, y)| PinDef {
                nummer: (*n).into(),
                name: String::new(),
                position: Punkt::mm(*x, *y),
                ..Default::default()
            })
            .collect(),
        grafik: Vec::new(),
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

/// Blatt 1: Spule -K1 bei 2.C… ; Blatt 2: Hauptkontakte und Hilfskontakte.
fn schuetz() -> (Projekt, Id, Id, Id) {
    let mut p = Projekt::neu("Test");
    // Test ist für A3 quer ausgelegt
    p.blattformat = crate::Blattformat::a3_quer();
    let s = [
        symbol("spule", SymbolArt::Spule, &[("A1", 0, -5), ("A2", 0, 5)]),
        symbol(
            "haupt",
            SymbolArt::Schliesser,
            &[
                ("1", -10, -5),
                ("2", -10, 5),
                ("3", 0, -5),
                ("4", 0, 5),
                ("5", 10, -5),
                ("6", 10, 5),
            ],
        ),
        symbol("no", SymbolArt::Schliesser, &[("13", 0, -5), ("14", 0, 5)]),
        symbol("nc", SymbolArt::Oeffner, &[("21", 0, -5), ("22", 0, 5)]),
        symbol("klemme", SymbolArt::Klemme, &[("1", 0, -5), ("2", 0, 5)]),
    ];
    for x in s {
        p.symbol_hinzufuegen(x).unwrap();
    }
    let b1 = p.blatt_anlegen("Steuerung");
    let b2 = p.blatt_anlegen("Haupt");
    let bei = |x, y| Lage::bei(Punkt::mm(x, y));
    // Spalte 2 (50..82,5 mm), Zeile C (67,5..95 mm)
    let spule = p.bauteil_setzen(b1, "spule", "-K1", bei(60, 80)).unwrap();
    p.bauteil_setzen(b1, "nc", "-K1", bei(150, 80)).unwrap();
    let haupt = p.bauteil_setzen(b2, "haupt", "-K1", bei(60, 50)).unwrap();
    let no = p.bauteil_setzen(b2, "no", "-K1", bei(200, 120)).unwrap();
    let _ = no;
    (p, spule, haupt, b2)
}

#[test]
fn kontaktspiegel_zeigt_alle_kontakte() {
    let (p, spule, _, _) = schuetz();
    let k = kontaktspiegel(&p, spule);
    let text: Vec<String> = k
        .iter()
        .map(|e| format!("{} {}", e.pins, e.verweis))
        .collect();
    assert_eq!(
        text,
        [
            "1/2 2.B2",
            "3/4 2.B2",
            "5/6 2.B2",
            "13/14 2.D6",
            "21/22 1.C5"
        ]
    );
    assert_eq!(k[4].art, SymbolArt::Oeffner);
}

#[test]
fn wechsler_steht_zu_dritt_im_kontaktspiegel() {
    let (mut p, spule, _, b2) = schuetz();
    let pins = [("11", 0, 5), ("12", -5, -5), ("14", 0, -5)];
    p.symbol_hinzufuegen(symbol("co", SymbolArt::Wechsler, &pins))
        .unwrap();
    // 14 hat schon der Schließer, 21 und 22 der Öffner: weiter ab 31
    let mut setzen = |name: &str, x| {
        let lage = Lage::bei(Punkt::mm(x, 120));
        let id = p.bauteil_setzen(b2, "co", name, lage).unwrap();
        let nummern = p.kennzeichen_aendern_mit_nummern(id, "-K1").unwrap();
        (id, nummern.unwrap())
    };
    let (erster, nummern) = setzen("-K98", 100);
    assert_eq!(nummern, "31/32/34");
    assert_eq!(setzen("-K99", 130).1, "41/42/44");
    let k = kontaktspiegel(&p, spule);
    let wechsler: Vec<(&str, &str)> = k
        .iter()
        .filter(|e| e.art == SymbolArt::Wechsler)
        .map(|e| (e.art.kurz(), e.pins.as_str()))
        .collect();
    assert_eq!(wechsler, [("W", "31/32/34"), ("W", "41/42/44")]);
    assert_eq!(querverweis(&p, erster), "1.C2");
}

#[test]
fn leistenname_nur_an_der_ersten_klemme() {
    let (mut p, _, _, b2) = schuetz();
    for (k, x, y) in [("-X1:1", 20, 9), ("-X1:2", 30, 9), ("-X1:3", 40, 8)] {
        p.bauteil_setzen(b2, "klemme", k, Lage::bei(Punkt::mm(x, y)))
            .unwrap();
    }
    let anfang = Leistenanfang::neu(p.blatt(b2).unwrap());
    assert!(anfang.ist_anfang("-X1", Punkt::mm(20, 9)));
    assert!(!anfang.ist_anfang("-X1", Punkt::mm(30, 9)));
    assert!(anfang.ist_anfang("-X1", Punkt::mm(40, 8)));
    assert!(anfang.ist_anfang("-X2", Punkt::mm(30, 9)));
}

#[test]
fn verzeichnis_gleich_wie_einzelne_fragen() {
    let (p, _, _, _) = schuetz();
    let g = Geraete::neu(&p);
    for (_, t) in alle_teile(&p) {
        assert_eq!(g.querverweis(t.id), querverweis(&p, t.id));
        assert_eq!(g.kontaktspiegel(t.id), kontaktspiegel(&p, t.id));
    }
    assert_eq!(g.teile("-K1").len(), 4);
    assert!(g.teile("-K2").is_empty());
    assert!(g.querverweis_auto(Id(999)).is_none());
}

#[test]
fn querverweis_am_kontakt() {
    let (mut p, spule, haupt, _) = schuetz();
    assert_eq!(querverweis(&p, haupt), "1.C2");
    // Spule selbst hat keinen Querverweis
    assert_eq!(querverweis(&p, spule), "");
    // Von Hand überschreiben und ausblenden
    p.blaetter[1].bauteile[0].verweis = Some("9.Z9".into());
    assert_eq!(querverweis(&p, haupt), "9.Z9");
    p.blaetter[1].bauteile[0].verweis = Some("-".into());
    assert_eq!(querverweis(&p, haupt), "");
    assert_eq!(querverweis_auto(&p, haupt).as_deref(), Some("1.C2"));
}

#[test]
fn geraeteteile_duerfen_kennzeichen_teilen_aber_nicht_pins() {
    let (mut p, _, _, b2) = schuetz();
    // Zweiter 13/14-Kontakt am selben Schütz: Anschluss doppelt
    assert_eq!(
        p.bauteil_setzen(b2, "no", "-K1", Lage::bei(Punkt::mm(300, 50))),
        Err(Fehler::KennzeichenDoppelt("-K1".into()))
    );
    assert!(p.pruefen().is_empty());
}

#[test]
fn klemmenplan_sortiert_und_mit_netz() {
    let (mut p, _, _, b2) = schuetz();
    for (nr, x) in [("10", 100), ("2", 120), ("PE", 140), ("1", 160)] {
        p.bauteil_setzen(
            b2,
            "klemme",
            format!("-X2:{nr}"),
            Lage::bei(Punkt::mm(x, 200)),
        )
        .unwrap();
    }
    // Klemme 1 oben an L1
    p.schiene_setzen(b2, "L1", Laenge::mm(180)).unwrap();
    p.leitung_ziehen(b2, &[Punkt::mm(160, 180), Punkt::mm(160, 195)])
        .unwrap();
    let plan = klemmenleisten(&p);
    let x2 = &plan["-X2"];
    let nummern: Vec<&str> = x2.iter().map(|k| k.nummer.as_str()).collect();
    assert_eq!(nummern, ["1", "2", "10", "PE"]);
    assert_eq!(x2[0].ziel_1, "L1");
    assert_eq!(x2[0].ziel_2, "");
    assert_eq!(x2[0].verweis, "2.G5");
}
