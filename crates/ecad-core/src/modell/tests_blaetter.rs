//! Tests: Blätter kopieren, sortieren, löschen.

use super::*;
use crate::geraete::{klemmenleisten, kontaktspiegel, querverweis};
use crate::modell::tests::zweipol;
use crate::platine::Platine;

/// Blatt 1: Spule -K1. Blatt 2: Kontakt -K1, Spule und Kontakt -K2, Klemme -X1:1,
/// Schiene, Leitung, Text und Raum. Blatt 3: leer.
fn plan() -> (Projekt, [Id; 3]) {
    let mut p = Projekt::neu("T");
    let mut symbol = |name: &str, art, a: &str, b: &str| {
        let mut s = zweipol(name, "K", a, b);
        s.art = art;
        p.symbol_hinzufuegen(s).unwrap();
    };
    symbol("spule", SymbolArt::Spule, "A1", "A2");
    symbol("no", SymbolArt::Schliesser, "13", "14");
    symbol("klemme", SymbolArt::Klemme, "1", "2");
    symbol("pfeil", SymbolArt::Unterbrechung, "1", "2");
    let b = ["Eins", "Zwei", "Drei"].map(|n| p.blatt_anlegen(n));
    let mut setzen = |blatt, symbol: &str, k: &str, x| {
        let lage = Lage::bei(Punkt::mm(x, 50));
        p.bauteil_setzen(blatt, symbol, k, lage).unwrap()
    };
    setzen(b[0], "spule", "-K1", 30);
    let kontakt = setzen(b[1], "no", "-K1", 30);
    setzen(b[1], "spule", "-K2", 60);
    setzen(b[1], "no", "-K2", 90);
    setzen(b[1], "klemme", "-X1:1", 120);
    setzen(b[1], "pfeil", "U1", 150);
    p.querverweis_setzen(kontakt, Some("9.Z9".into())).unwrap();
    p.schiene_setzen(b[1], "L1", Laenge::mm(20)).unwrap();
    let l = p
        .leitung_ziehen(b[1], &[Punkt::mm(30, 45), Punkt::mm(30, 20)])
        .unwrap();
    let l = p.leitung_mut(l).unwrap();
    (l.nummer, l.farbe) = ("2.1".into(), "BK".into());
    p.text_setzen(b[1], Punkt::mm(5, 5), "-K2 hält sich", Laenge::mm(3))
        .unwrap();
    p.raum_anlegen(b[1], "Flur", Punkt::mm(0, 0), Punkt::mm(9, 9))
        .unwrap();
    (p, b)
}

fn namen(p: &Projekt) -> Vec<&str> {
    p.blaetter.iter().map(|b| b.name.as_str()).collect()
}

fn kennzeichen(p: &Projekt, blatt: Id) -> Vec<&str> {
    let teile = &p.blatt(blatt).unwrap().bauteile;
    teile.iter().map(|t| t.kennzeichen.as_str()).collect()
}

#[test]
fn verschieben_und_querverweise() {
    let (mut p, [b1, b2, b3]) = plan();
    let spule = p.blatt(b1).unwrap().bauteile[0].id;
    let kontakt = p.blatt(b2).unwrap().bauteile[2].id;
    let ort = |p: &Projekt| kontaktspiegel(p, spule)[0].verweis.clone();
    assert!(ort(&p).starts_with("2."));
    p.blatt_verschieben(b2, 3).unwrap();
    assert_eq!(namen(&p), ["Eins", "Drei", "Zwei"]);
    // Kontaktspiegel und Querverweis kennen die neue Nummer
    assert!(ort(&p).starts_with("3."));
    assert!(querverweis(&p, kontakt).starts_with("3."));
    p.blatt_verschieben(b2, 1).unwrap();
    assert_eq!(namen(&p), ["Zwei", "Eins", "Drei"]);
    assert_eq!(p.blatt_nummer(b1), Some(2));
    // Zu groß = ans Ende, 0 = an den Anfang, gleiche Stelle = nichts
    p.blatt_verschieben(b1, 99).unwrap();
    assert_eq!(namen(&p), ["Zwei", "Drei", "Eins"]);
    p.blatt_verschieben(b3, 0).unwrap();
    p.blatt_verschieben(b3, 1).unwrap();
    assert_eq!(namen(&p), ["Drei", "Zwei", "Eins"]);
    let fremd = Id(9999);
    let fehlt = Err(Fehler::BlattUnbekannt(fremd));
    assert_eq!(p.blatt_verschieben(fremd, 1), fehlt);
}

#[test]
fn loeschen_bis_auf_das_letzte() {
    let (mut p, [b1, b2, b3]) = plan();
    let platine = Platine {
        blaetter: vec![b1, b2],
        ..Default::default()
    };
    p.platine = Some(platine);
    let weg = p.blatt_loeschen(b2).unwrap();
    assert_eq!(weg.name, "Zwei");
    assert_eq!(p.blatt_nummer(b3), Some(2));
    assert_eq!(p.platine.as_ref().unwrap().blaetter, [b1]);
    // Einziges Platinen-Blatt: Die Liste wird nicht leer (leer = alle Blätter)
    p.blatt_loeschen(b1).unwrap();
    assert_eq!(p.platine.as_ref().unwrap().blaetter, [b1]);
    assert_eq!(p.blatt_loeschen(b3), Err(Fehler::LetztesBlatt));
    assert_eq!(p.blatt_loeschen(b1), Err(Fehler::BlattUnbekannt(b1)));
    assert!(p.pruefen().is_empty());
}

#[test]
fn kopie_steht_dahinter_mit_neuen_geraeten() {
    let (mut p, [_, b2, b3]) = plan();
    let vorher = p.blatt(b2).unwrap().clone();
    let k = p.blatt_kopieren(b2).unwrap();
    assert_eq!(namen(&p), ["Eins", "Zwei", "Zwei (Kopie)", "Drei"]);
    assert_eq!(p.blatt_nummer(b3), Some(4));
    assert_eq!(*p.blatt(b2).unwrap(), vorher, "Original bleibt gleich");
    assert!(p.pruefen().is_empty());
    // -K2 bleibt ein Schütz mit Spule und Kontakt. Unterbrechungen behalten
    // ihren Namen: Darüber sind Blätter verbunden.
    assert_eq!(kennzeichen(&p, k), ["-K3", "-K4", "-K4", "-X2:1", "U1"]);
    let neu = p.blatt(k).unwrap().clone();
    let lagen = |b: &Blatt| b.bauteile.iter().map(|t| t.lage).collect::<Vec<_>>();
    assert_eq!(lagen(&neu), lagen(&vorher));
    assert_eq!(neu.texte[0].text, "-K4 hält sich");
    assert_eq!(neu.raeume[0].name, "Flur");
    assert_eq!(neu.schienen[0].y, vorher.schienen[0].y);
    // Farbe bleibt, die Nummer gehört zum alten Netz
    let l = &neu.leitungen[0];
    assert_eq!((l.nummer.as_str(), l.farbe.as_str()), ("", "BK"));
    assert_eq!(neu.bauteile[0].verweis, None, "Hand-Verweis meinte -K1");
    assert_eq!(klemmenleisten(&p).len(), 2);
}

#[test]
fn ausgeblendete_verweise_bleiben_ausgeblendet() {
    let (mut p, [_, b2, _]) = plan();
    let kontakt = p.blatt(b2).unwrap().bauteile[0].id;
    p.querverweis_setzen(kontakt, Some("-".into())).unwrap();
    let k = p.blatt_kopieren(b2).unwrap();
    let neu = &p.blatt(k).unwrap().bauteile[0];
    assert_eq!(neu.verweis.as_deref(), Some("-"));
}

#[test]
fn namen_der_kopien() {
    let mut p = Projekt::neu("T");
    let a = p.blatt_anlegen("Motor (Pumpe)");
    let b = p.blatt_kopieren(a).unwrap();
    // Kopie der Kopie zählt weiter
    p.blatt_kopieren(b).unwrap();
    p.blatt_kopieren(a).unwrap();
    assert_eq!(
        namen(&p),
        [
            "Motor (Pumpe)",
            "Motor (Pumpe) (Kopie 3)",
            "Motor (Pumpe) (Kopie)",
            "Motor (Pumpe) (Kopie 2)",
        ]
    );
}
