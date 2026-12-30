//! Tests: Neue Symbole im Plan ändern nie eine Verbindung.

use super::*;
use crate::{Drehung, netzliste};

/// Symbol "geraet" mit Anschlüssen (Nummer, x, y in mm) und einem Kasten.
fn geraet(pins: &[(&str, f64, f64)]) -> SymbolDef {
    let pin = |(nummer, x, y): &(&str, f64, f64)| PinDef {
        nummer: nummer.to_string(),
        position: Punkt::mm_f(*x, *y),
        ..Default::default()
    };
    SymbolDef {
        name: "geraet".into(),
        kennbuchstabe: "K".into(),
        art: SymbolArt::Allgemein,
        pins: pins.iter().map(pin).collect(),
        grafik: vec![Form::rechteck_mm((-2.5, -2.5), (2.5, 2.5))],
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

const ALT: [(&str, f64, f64); 3] = [("1", 0.0, -5.0), ("2", 0.0, 5.0), ("3", 5.0, 0.0)];

/// -K1 gerade und -K2 gedreht, an den Anschlüssen 1 und 2 je eine Leitung zu einer
/// Klemme. Anschluss 3 bleibt frei.
fn plan() -> (Projekt, Id) {
    let mut p = Projekt::neu("Test");
    let mut klemme = geraet(&[("1", 0.0, 0.0)]);
    klemme.name = "klemme".into();
    klemme.grafik.clear();
    p.symbol_hinzufuegen(klemme).unwrap();
    p.symbol_hinzufuegen(geraet(&ALT)).unwrap();
    let b = p.blatt_anlegen("1");
    for (k, x, drehung) in [("-K1", 50, Drehung::Grad0), ("-K2", 120, Drehung::Grad90)] {
        let mut lage = Lage::bei(Punkt::mm(x, 100));
        lage.drehung = drehung;
        let id = p.bauteil_setzen(b, "geraet", k, lage).unwrap();
        for (i, pin) in p.pin_punkte(id).into_iter().take(2).enumerate() {
            let q = pin - lage.position;
            let ende = lage.position + Punkt::neu(Laenge(q.x.0 * 6), Laenge(q.y.0 * 6));
            let x = format!("-X{}:{}", &k[2..], i + 1);
            p.bauteil_setzen(b, "klemme", x, Lage::bei(ende)).unwrap();
            p.leitung_ziehen(b, &[pin, ende]).unwrap();
        }
    }
    (p, b)
}

/// Alle Verbindungen als Text, z. B. "-K1:1 -X1:1:1".
fn verbindungen(p: &Projekt, b: Id) -> Vec<String> {
    let liste = netzliste(p, b).unwrap();
    let mut v: Vec<String> = liste
        .netze
        .iter()
        .map(|n| {
            let namen: Vec<_> = n.anschluesse.iter().map(|a| a.to_string()).collect();
            namen.join(" ")
        })
        .collect();
    v.sort();
    v
}

#[test]
fn neue_zeichnung_laesst_alles_andere_liegen() {
    let (mut p, b) = plan();
    let blatt = p.blatt(b).unwrap().clone();
    let mut neu = geraet(&ALT);
    neu.grafik.push(Form::kreis_mm((0.0, 0.0), 2.0));
    assert_eq!(p.symbol_erneuern(neu.clone()), Ok(2));
    assert_eq!(p.symbole["geraet"], neu);
    assert_eq!(p.blatt(b).unwrap(), &blatt);
    // Unbekannter Name
    neu.name = "anders".into();
    let unbekannt = Fehler::SymbolUnbekannt("anders".into());
    assert_eq!(p.symbol_erneuern(neu), Err(unbekannt));
}

#[test]
fn leitungen_gehen_zu_verschobenen_anschluessen() {
    let (start, b) = plan();
    let vorher = verbindungen(&start, b);
    assert_eq!(vorher.len(), 4);
    for (name, eins, zwei) in [
        ("weiter außen", (0.0, -7.5), (0.0, 7.5)),
        ("weiter innen", (0.0, -2.5), (0.0, 2.5)),
        ("zur Seite", (-2.5, -5.0), (2.5, 5.0)),
        ("ganz woanders", (-5.0, 0.0), (0.0, 7.5)),
    ] {
        let mut p = start.clone();
        let neu = geraet(&[
            ("1", eins.0, eins.1),
            ("2", zwei.0, zwei.1),
            ("3", 5.0, 0.0),
        ]);
        assert_eq!(p.symbol_erneuern(neu), Ok(2), "{name}");
        assert_eq!(verbindungen(&p, b), vorher, "{name}");
        for l in &p.blatt(b).unwrap().leitungen {
            let gerade = l.strecken().all(|(a, z)| a.x == z.x || a.y == z.y);
            assert!(gerade, "{name}: {:?}", l.punkte);
        }
        assert!(p.pruefen().is_empty(), "{name}");
    }
}

#[test]
fn fehlender_anschluss() {
    let (mut p, b) = plan();
    let k1 = p.bauteil("-K1").unwrap().id;
    let eigene = [("3", "33")].map(|(a, z)| (a.to_string(), z.to_string()));
    p.anschluesse_setzen(k1, &eigene.into()).unwrap();
    let vorher = p.clone();
    // An 2 hängt eine Leitung: Das Symbol bleibt
    let e = p.symbol_erneuern(geraet(&[ALT[0], ALT[2]])).unwrap_err();
    assert!(e.to_string().contains("bei -K1:2"), "{e}");
    assert_eq!(p, vorher);
    // 3 ist überall frei und darf weg, die eigene Nummer auch
    let verbunden = verbindungen(&p, b);
    assert_eq!(p.symbol_erneuern(geraet(&ALT[..2])), Ok(2));
    assert_eq!(verbindungen(&p, b), verbunden);
    assert!(p.bauteil("-K1").unwrap().anschluesse.is_empty());
}

#[test]
fn neuer_anschluss_verbindet_nichts_von_selbst() {
    let (mut p, b) = plan();
    let mit_4 = |x: f64, y: f64| geraet(&[ALT[0], ALT[1], ALT[2], ("4", x, y)]);
    let vorher = p.clone();
    // Am Ende der Leitung von Anschluss 1: Das wäre eine neue Verbindung
    let e = p.symbol_erneuern(mit_4(0.0, -30.0)).unwrap_err();
    assert!(e.to_string().contains("bei -K1:"), "{e}");
    assert_eq!(p, vorher);
    // Daneben ist es einfach ein freier Anschluss
    assert_eq!(p.symbol_erneuern(mit_4(-5.0, 0.0)), Ok(2));
    let offen = netzliste(&p, b).unwrap().offene_pins;
    assert!(offen.iter().any(|a| a.to_string() == "-K1:4"));
}

#[test]
fn getauschte_anschluesse_bleiben_beim_alten() {
    let (mut p, _) = plan();
    let vorher = p.clone();
    let getauscht = geraet(&[("2", 0.0, -5.0), ("1", 0.0, 5.0), ALT[2]]);
    let e = p.symbol_erneuern(getauscht).unwrap_err();
    assert!(e.to_string().contains("-K1:1"), "{e}");
    assert_eq!(p, vorher);
}

#[test]
fn vergleich_nennt_die_unterschiede() {
    let (p, _) = plan();
    let gleich = geraet(&ALT);
    let vergleichen = |aktuell: &SymbolDef| {
        let mut liste = p.symbole_vergleichen(|n| (n == "geraet").then_some(aktuell));
        assert!(liste.len() < 2);
        liste.pop()
    };
    assert_eq!(vergleichen(&gleich), None);
    let mut zeichnung = gleich.clone();
    zeichnung.grafik.clear();
    let u = vergleichen(&zeichnung).unwrap();
    assert_eq!((u.bauteile, u.text().as_str()), (2, "neue Zeichnung"));
    assert!(u.gleiche_anschluesse());
    let andere = geraet(&[("1", 0.0, -7.5), ("3", 5.0, 0.0), ("4", -5.0, 0.0)]);
    let u = vergleichen(&andere).unwrap();
    let soll = "Anschluss 1 verschoben, Anschluss 4 neu, Anschluss 2 fehlt";
    assert_eq!(u.text(), soll);
    assert!(!u.gleiche_anschluesse());
    let mut angaben = gleich;
    angaben.kennbuchstabe = "Q".into();
    assert_eq!(vergleichen(&angaben).unwrap().text(), "andere Angaben");
}
