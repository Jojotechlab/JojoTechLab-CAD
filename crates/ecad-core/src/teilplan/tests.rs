use super::*;
use crate::modell::PinDef;

fn symbol(name: &str, art: SymbolArt, a: &str, b: &str) -> SymbolDef {
    let pin = |n: &str, y| PinDef {
        nummer: n.into(),
        position: Punkt::mm(0, y),
        ..Default::default()
    };
    SymbolDef {
        name: name.into(),
        kennbuchstabe: "K".into(),
        art,
        pins: vec![pin(a, -5), pin(b, 5)],
        grafik: Vec::new(),
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

/// Kontakt -K1 über Spule -K1, Leitung dazwischen, Leitung nach oben hinaus.
fn plan() -> (Projekt, Id) {
    let mut p = Projekt::neu("T");
    p.symbol_hinzufuegen(symbol("no", SymbolArt::Schliesser, "13", "14"))
        .unwrap();
    p.symbol_hinzufuegen(symbol("spule", SymbolArt::Spule, "A1", "A2"))
        .unwrap();
    let b = p.blatt_anlegen("1");
    p.bauteil_setzen(b, "no", "-K1", Lage::bei(Punkt::mm(50, 50)))
        .unwrap();
    p.bauteil_setzen(b, "spule", "-K1", Lage::bei(Punkt::mm(50, 80)))
        .unwrap();
    p.leitung_ziehen(b, &[Punkt::mm(50, 55), Punkt::mm(50, 75)])
        .unwrap();
    p.leitung_ziehen(b, &[Punkt::mm(50, 10), Punkt::mm(50, 45)])
        .unwrap();
    (p, b)
}

#[test]
fn kopieren_haelt_geraete_zusammen() {
    let (mut p, b) = plan();
    let ids = p.im_rechteck(b, Punkt::mm(60, 90), Punkt::mm(40, 40));
    assert_eq!(ids.len(), 3, "Leitung nach außen ist nicht dabei");
    let teil = p.teilplan(b, &ids, Laenge::mm_f(2.5));
    let neu = p.teilplan_einfuegen(b, &teil, Punkt::mm(100, 50)).unwrap();
    assert_eq!(neu.len(), 3);
    let namen: Vec<&str> = p.blaetter[0]
        .bauteile
        .iter()
        .map(|t| t.kennzeichen.as_str())
        .collect();
    assert_eq!(namen, ["-K1", "-K1", "-K2", "-K2"]);
    let spule = &p.blaetter[0].bauteile[3];
    assert_eq!(spule.lage.position, Punkt::mm(100, 80));
    assert!(p.pruefen().is_empty());
    // In ein leeres Projekt: Symbole kommen mit, Namen bleiben
    let mut q = Projekt::neu("Q");
    let c = q.blatt_anlegen("1");
    q.teilplan_einfuegen(c, &teil, Punkt::mm(0, 0)).unwrap();
    assert_eq!(q.blaetter[0].bauteile[0].kennzeichen, "-K1");
    let text = serde_json::to_string(&teil).unwrap();
    assert_eq!(serde_json::from_str::<Teilplan>(&text).unwrap(), teil);
}

#[test]
fn eigene_anschlussnummern_bleiben() {
    let (mut p, b) = plan();
    let id = p
        .bauteil_setzen(b, "no", "-K9", Lage::bei(Punkt::mm(90, 50)))
        .unwrap();
    p.kennzeichen_aendern_mit_nummern(id, "-K1").unwrap();
    let ids = p.blaetter[0].bauteile.iter().map(|t| t.id).collect();
    let teil = p.teilplan(b, &ids, Laenge::mm(1));
    p.teilplan_einfuegen(b, &teil, Punkt::mm(200, 50)).unwrap();
    let letzter = p.blaetter[0].bauteile.last().unwrap();
    assert_eq!(p.pins_von(letzter), ["23", "24"]);
}

#[test]
fn klemmen_bekommen_neue_leiste() {
    assert_eq!(zerlegen("=A1+S1-K3:5"), Some(("=A1+S1-", "K", ":5")));
    assert_eq!(zerlegen("-UV"), None);
    let mut p = Projekt::neu("T");
    p.symbol_hinzufuegen(symbol("klemme", SymbolArt::Klemme, "1", "2"))
        .unwrap();
    let b = p.blatt_anlegen("1");
    for n in 1..=2 {
        let lage = Lage::bei(Punkt::mm(10 * n, 10));
        p.bauteil_setzen(b, "klemme", format!("-X1:{n}"), lage)
            .unwrap();
    }
    let ids = p.blaetter[0].bauteile.iter().map(|t| t.id).collect();
    let teil = p.teilplan(b, &ids, Laenge::mm(1));
    p.teilplan_einfuegen(b, &teil, Punkt::mm(10, 50)).unwrap();
    assert_eq!(p.blaetter[0].bauteile[3].kennzeichen, "-X2:2");
}

#[test]
fn gruppe_schieben_laesst_aussen_fest() {
    let (mut p, b) = plan();
    let ids = p.im_rechteck(b, Punkt::mm(40, 40), Punkt::mm(60, 90));
    p.gruppe_schieben(b, &ids, Punkt::mm(20, 0));
    let l = &p.blaetter[0].leitungen;
    assert_eq!(l[0].punkte, [Punkt::mm(70, 55), Punkt::mm(70, 75)]);
    // Außen hängt fest, innen ging mit: Knick dazwischen
    assert_eq!(l[1].punkte[0], Punkt::mm(50, 10));
    assert_eq!(*l[1].punkte.last().unwrap(), Punkt::mm(70, 45));
    let netze = crate::netzliste(&p, b).unwrap();
    assert!(netze.netz_von("-K1", "14").unwrap().anschluesse.len() == 2);
    assert_eq!(p.gruppe_loeschen(&ids), 3);
    assert!(p.blaetter[0].bauteile.is_empty());
}

#[test]
fn ausgeschnittener_kontakt_bleibt_beim_schuetz() {
    let (mut p, b) = plan();
    let b2 = p.blatt_anlegen("2");
    let kontakt = p.blaetter[0].bauteile[0].id;
    let ids = BTreeSet::from([kontakt]);
    let mut t = p.teilplan(b, &ids, Laenge::mm_f(2.5));
    t.ausgeschnitten = true;
    p.gruppe_loeschen(&ids);
    p.teilplan_einfuegen(b2, &t, Punkt::mm(20, 20)).unwrap();
    assert_eq!(p.blatt(b2).unwrap().bauteile[0].kennzeichen, "-K1");
    // Zum zweiten Mal ist 13/14 belegt: neues Gerät
    p.teilplan_einfuegen(b2, &t, Punkt::mm(60, 20)).unwrap();
    assert_eq!(p.blatt(b2).unwrap().bauteile[1].kennzeichen, "-K2");
}

#[test]
fn kennzeichen_im_text_gehen_mit() {
    let namen = BTreeMap::from([("-K1".to_string(), "-K4".to_string())]);
    let u = |t: &str| umbenennen(t, &namen);
    assert_eq!(
        u("-K1 schaltet, siehe -K1:13"),
        "-K4 schaltet, siehe -K4:13"
    );
    assert_eq!(u("-K10 und -K1"), "-K10 und -K4");
    assert_eq!(u(""), "");
}
