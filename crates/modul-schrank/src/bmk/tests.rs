// Tests für bmk.rs (ausgelagert, unverändert).

use super::*;
use ecad_core::{Lage, Punkt};

#[test]
fn zerlegen_und_zusammensetzen() {
    let b = Bmk::zerlegen("=A1+S2-K1:13").unwrap();
    assert_eq!(b.anlage, ["A1"]);
    assert_eq!(b.ort, ["S2"]);
    assert_eq!(b.produkt, ["K1"]);
    assert_eq!(b.anschluss.as_deref(), Some("13"));
    assert_eq!(b.to_string(), "=A1+S2-K1:13");
    assert_eq!(b.geraet(), Some(("K".into(), Some(1))));
    assert_eq!(b.hauptklasse(), Some('K'));

    let m = Bmk::zerlegen("=A1=M2-A1-K12").unwrap();
    assert_eq!(m.anlage, ["A1", "M2"]);
    assert_eq!(m.produkt, ["A1", "K12"]);
    assert_eq!(m.mit_nummer(3).to_string(), "=A1=M2-A1-K3");

    assert_eq!(
        Bmk::zerlegen("-UV").unwrap().geraet(),
        Some(("UV".into(), None))
    );
    assert_eq!(
        Bmk::zerlegen("-X1:PE")
            .unwrap()
            .ohne_anschluss()
            .to_string(),
        "-X1"
    );
}

#[test]
fn falsche_schreibweisen() {
    assert_eq!(Bmk::zerlegen(""), Err(BmkFehler::Leer));
    assert_eq!(Bmk::zerlegen("K1"), Err(BmkFehler::OhneVorzeichen));
    assert_eq!(Bmk::zerlegen("-K1-"), Err(BmkFehler::TeilLeer));
    assert_eq!(Bmk::zerlegen("-K1:"), Err(BmkFehler::TeilLeer));
    assert_eq!(Bmk::zerlegen("-K 1"), Err(BmkFehler::Zeichen(' ')));
    assert_eq!(Bmk::zerlegen("-K1+S1"), Err(BmkFehler::Reihenfolge));
}

#[test]
fn kennbuchstaben() {
    assert_eq!(kennbuchstabe('k').unwrap().0, "Signale verarbeiten");
    assert!(kennbuchstabe('Q').is_some());
    assert!(kennbuchstabe('Z').is_none());
    assert!(kennbuchstabe('L').is_none());
}

#[test]
fn beispiel_hat_keine_warnungen() {
    let (p, _) = ecad_lib::beispiel::schalter_lampe();
    assert_eq!(pruefen(&p), []);
}

#[test]
fn pruefen_findet_fehler() {
    let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
    p.bauteil_setzen(b, "schliesser", "K7", Lage::bei(Punkt::mm(300, 100)))
        .unwrap();
    p.bauteil_setzen(b, "schliesser", "-Z1", Lage::bei(Punkt::mm(320, 100)))
        .unwrap();
    let f = pruefen(&p);
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f[0].warnung && f[0].text.contains("muss mit"));
    assert!(!f[1].warnung && f[1].text.contains("\"Z\""));
}

#[test]
fn uebersicht_fasst_geraete_zusammen() {
    let (p, _) = ecad_lib::beispiel::schalter_lampe();
    let u = uebersicht(&p);
    let k1 = u.iter().find(|g| g.kennzeichen == "-K1").unwrap();
    assert!(k1.teile >= 2, "{k1:?}");
    assert_eq!(k1.aufgabe, "Signale verarbeiten");
    // Klemmen einer Leiste = ein Gerät
    let leisten: Vec<_> = u
        .iter()
        .filter(|g| g.kennzeichen.starts_with("-X"))
        .collect();
    assert!(leisten.iter().all(|g| !g.kennzeichen.contains(':')));
}

/// Kleines Projekt: zwei Schütze in falscher Reihenfolge.
fn zwei_schuetze() -> (Projekt, Id, Id, Id) {
    let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
    let b2 = p.blatt_anlegen("Steuerung");
    // -K8 links, -K5 rechts → nach dem Nummerieren -K1 (links) …
    let spule = p
        .symbole
        .values()
        .find(|s| s.art == ecad_core::SymbolArt::Spule)
        .unwrap()
        .name
        .clone();
    let links = p
        .bauteil_setzen(b2, &spule, "-K8", Lage::bei(Punkt::mm(60, 100)))
        .unwrap();
    let rechts = p
        .bauteil_setzen(b2, &spule, "-K5", Lage::bei(Punkt::mm(200, 100)))
        .unwrap();
    let kontakt = p
        .bauteil_setzen(b, "schliesser", "-K5", Lage::bei(Punkt::mm(300, 60)))
        .unwrap();
    (p, links, rechts, kontakt)
}

#[test]
fn nummerieren_in_lesereihenfolge() {
    let (mut p, links, rechts, kontakt) = zwei_schuetze();
    let plan = nummerieren_plan(&p);
    assert!(plan_konflikte(&p, &plan).is_empty(), "{plan:?}");
    anwenden(&mut p, &plan);
    let k = |id| p.bauteil_nach_id(id).unwrap().kennzeichen.clone();
    // Auf Blatt 1 gibt es schon -K1 (Beispiel), Kontakt -K5 steht auch auf Blatt 1
    assert_ne!(k(links), k(rechts));
    // Kontakt gehört weiter zu seiner Spule
    assert_eq!(k(kontakt), k(rechts));
    // Lückenlos: -K1, -K2, -K3
    let mut alle: Vec<String> = uebersicht(&p)
        .into_iter()
        .map(|g| g.kennzeichen)
        .filter(|k| k.starts_with("-K"))
        .collect();
    alle.sort();
    assert_eq!(alle, ["-K1", "-K2", "-K3"]);
    // Zweimal nummerieren ändert nichts mehr
    assert_eq!(nummerieren_plan(&p), []);
    assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
}

#[test]
fn klemmen_behalten_nummer() {
    let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
    // Die letzte Leiste bekommt eine hohe Nummer: -X9
    let leisten: std::collections::BTreeSet<String> = p
        .blaetter
        .iter()
        .flat_map(|b| &b.bauteile)
        .filter_map(|t| t.kennzeichen.split_once(':').map(|(l, _)| l.to_string()))
        .filter(|l| l.starts_with("-X"))
        .collect();
    let letzte = leisten.iter().next_back().unwrap().clone();
    let mut klemmen_vorher = Vec::new();
    for t in p.blaetter.iter_mut().flat_map(|b| &mut b.bauteile) {
        if let Some(nr) = t
            .kennzeichen
            .strip_prefix(&format!("{letzte}:"))
            .map(str::to_string)
        {
            t.kennzeichen = format!("-X9:{nr}");
            klemmen_vorher.push((t.id, nr.to_string()));
        }
    }
    assert!(p.pruefen().is_empty());
    let plan = nummerieren_plan(&p);
    anwenden(&mut p, &plan);
    assert!(p.pruefen().is_empty());
    // Klemmennummern bleiben, keine -X9 mehr, Leisten lückenlos
    for (id, nr) in klemmen_vorher {
        let k = &p.bauteil_nach_id(id).unwrap().kennzeichen;
        assert!(
            k.ends_with(&format!(":{nr}")) && !k.starts_with("-X9"),
            "{k}"
        );
    }
    let n = uebersicht(&p)
        .iter()
        .filter(|g| g.kennzeichen.starts_with("-X"))
        .count();
    for i in 1..=n {
        assert!(
            p.blaetter
                .iter()
                .flat_map(|b| &b.bauteile)
                .any(|t| t.kennzeichen.starts_with(&format!("-X{i}:")))
        );
    }
}

#[test]
fn kabel_wandern_beim_umbenennen_mit() {
    let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
    crate::beispiel_blatt(&mut p).unwrap();
    let von = p.kabel[0].von.clone();
    let blatt = p.blaetter[p.blaetter.len() - 2].id; // Motor Hauptstrom
    let plan = anlage_ort_plan(&p, blatt, "", "S1").unwrap();
    anwenden(&mut p, &plan);
    assert_eq!(p.kabel[0].von, format!("+S1{von}"));
    assert_eq!(crate::kabel::adern(&p, &p.kabel[0].clone()).belegt, 4);
}

#[test]
fn anlage_und_ort_setzen() {
    let (mut p, b) = ecad_lib::beispiel::schalter_lampe();
    let plan = anlage_ort_plan(&p, b, "A1", "+S1").unwrap();
    assert!(!plan.is_empty());
    anwenden(&mut p, &plan);
    let t = &p.blatt(b).unwrap().bauteile[0];
    assert!(t.kennzeichen.starts_with("=A1+S1-"), "{}", t.kennzeichen);
    // Wieder entfernen
    let plan = anlage_ort_plan(&p, b, "", "").unwrap();
    anwenden(&mut p, &plan);
    assert!(p.blatt(b).unwrap().bauteile[0].kennzeichen.starts_with('-'));
    assert!(anlage_ort_plan(&p, b, "A 1", "").is_err());
}

#[test]
fn nummerieren_nimmt_schrank_und_platine_mit() {
    let (mut p, links, rechts, _) = zwei_schuetze();
    let einbau = |k: &str, x| ecad_core::aufbau::Einbau {
        kennzeichen: k.into(),
        position: Punkt::mm(x, 100),
        ..Default::default()
    };
    // Namen tauschen, damit sich beim Nummerieren etwas überkreuzt
    p.platten
        .push(ecad_core::aufbau::Montageplatte::leer("P", 600, 800));
    p.platten[0].geraete = vec![einbau("-K8", 100), einbau("-K5", 200)];
    let teil = |k: &str| ecad_core::platine::PlatinenTeil {
        kennzeichen: k.into(),
        footprint: "x".into(),
        lage: Lage::default(),
        unten: false,
        netze: [("1".to_string(), format!("Netz({k}:A1)"))].into(),
    };
    p.platine = Some(ecad_core::platine::Platine {
        teile: vec![teil("-K8"), teil("-K5")],
        ..Default::default()
    });
    let plan = nummerieren_plan(&p);
    anwenden(&mut p, &plan);
    let k = |id| p.bauteil_nach_id(id).unwrap().kennzeichen.clone();
    let x = |k: &str| p.platten[0].einbau(k).unwrap().position.x;
    assert_eq!(x(&k(links)), ecad_core::Laenge::mm(100));
    assert_eq!(x(&k(rechts)), ecad_core::Laenge::mm(200));
    let platine = p.platine.as_ref().unwrap();
    for (i, id) in [links, rechts].into_iter().enumerate() {
        assert_eq!(platine.teile[i].kennzeichen, k(id));
        assert_eq!(platine.teile[i].netze["1"], format!("Netz({}:A1)", k(id)));
    }
}
