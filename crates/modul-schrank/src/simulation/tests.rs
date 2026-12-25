use super::*;
use crate::bausteine::{Baustein, bausteine};
use ecad_core::{Punkt, alle_netzlisten};

fn plan(name: &str) -> (Projekt, Schaltung) {
    let mut p = Projekt::neu("T");
    let b = p.blatt_anlegen("1");
    let alle: Vec<Baustein> = bausteine();
    let bs = alle.iter().find(|b| b.name == name).expect(name);
    p.teilplan_einfuegen(b, &bs.teil, Punkt::mm(20, 20))
        .unwrap();
    let s = Schaltung::neu(&p, &alle_netzlisten(&p));
    (p, s)
}

/// Text am ersten Teil mit diesem Symbol.
fn wie(p: &Projekt, b: &Bild, symbol: &str) -> String {
    let t = p.blaetter[0].bauteile.iter().find(|t| t.symbol == symbol);
    b.an.get(&t.unwrap().id).cloned().unwrap_or_default()
}

fn druecken(s: &Schaltung, z: &mut Zustand, taster: &str) -> Bild {
    assert_eq!(s.bedienung(taster), Some(Bedienung::Taster), "{taster}");
    z.betaetigt.insert(taster.into());
    let gedrueckt = s.rechnen(z, 0.1);
    assert!(gedrueckt.warnungen.is_empty(), "{:?}", gedrueckt.warnungen);
    z.betaetigt.clear();
    s.rechnen(z, 0.1)
}

#[test]
fn selbsthaltung_haelt_und_faellt_ab() {
    let (_, s) = plan("Selbsthaltung");
    let mut z = Zustand::default();
    assert!(s.rechnen(&mut z, 0.0).an.is_empty());
    druecken(&s, &mut z, "-S2");
    assert!(z.angezogen.contains_key("-Q1"), "hält sich selbst");
    druecken(&s, &mut z, "-S1");
    assert!(z.angezogen.is_empty(), "Aus-Taster");
}

#[test]
fn direktanlauf_laeuft_und_motorschutz_schaltet_ab() {
    let (p, s) = plan("Direktanlauf");
    let mut z = Zustand::default();
    let b = druecken(&s, &mut z, "-S2");
    assert_eq!(wie(&p, &b, "motor"), "läuft rechts herum");
    // Motorschutz aus: Hilfskontakt öffnet, Schütz fällt ab und bleibt aus
    assert_eq!(s.bedienung("-Q1"), Some(Bedienung::Schalter));
    z.aus.insert("-Q1".into());
    s.rechnen(&mut z, 0.1);
    z.aus.clear();
    let b = s.rechnen(&mut z, 0.1);
    assert_eq!(wie(&p, &b, "motor"), "");
}

#[test]
fn wendeschaltung_verriegelt() {
    let (p, s) = plan("Wendeschaltung");
    let mut z = Zustand::default();
    let b = druecken(&s, &mut z, "-S2");
    assert_eq!(wie(&p, &b, "motor"), "läuft rechts herum");
    // Links drücken, während rechts läuft: gesperrt
    let b = druecken(&s, &mut z, "-S3");
    assert_eq!(wie(&p, &b, "motor"), "läuft rechts herum");
    druecken(&s, &mut z, "-S1");
    let b = druecken(&s, &mut z, "-S3");
    assert_eq!(wie(&p, &b, "motor"), "läuft links herum");
    // Beide Taster gleichzeitig: nie ein Kurzschluss
    let mut z = Zustand {
        betaetigt: ["-S2", "-S3"].map(String::from).into(),
        ..Zustand::default()
    };
    let b = s.rechnen(&mut z, 0.1);
    assert!(
        !b.warnungen.iter().any(|w| w.contains("Kurzschluss")),
        "{:?}",
        b.warnungen
    );
}

#[test]
fn stern_dreieck_schaltet_nach_der_zeit_um() {
    let (p, s) = plan("Stern-Dreieck");
    let mut z = Zustand::default();
    let b = druecken(&s, &mut z, "-S2");
    assert_eq!(wie(&p, &b, "motor_6"), "läuft rechts herum, Stern");
    assert!(b.zeit_laeuft);
    let b = s.rechnen(&mut z, ZEIT_SEKUNDEN);
    assert!(b.warnungen.is_empty(), "{:?}", b.warnungen);
    assert_eq!(wie(&p, &b, "motor_6"), "läuft rechts herum, Dreieck");
    let b = druecken(&s, &mut z, "-S1");
    assert_eq!(wie(&p, &b, "motor_6"), "");
}

#[test]
fn kurzschluss_wird_gemeldet() {
    let mut p = Projekt::neu("T");
    crate::symbole_hinzufuegen(&mut p);
    let b = p.blatt_anlegen("1");
    p.schienen_satz_standard(b, ecad_core::SchienenSatz::Steuerspannung)
        .unwrap();
    let y = |p: &Projekt, i: usize| p.blaetter[0].schienen[i].y;
    let lage = ecad_core::Lage::bei(Punkt::mm(60, 100));
    p.bauteil_setzen(b, "taster", "-S1", lage).unwrap();
    let (oben, unten) = (y(&p, 0), y(&p, 1));
    let x = ecad_core::Laenge::mm(60);
    for (a, e) in [(oben, 95), (unten, 105)] {
        p.leitung_ziehen(b, &[Punkt::neu(x, a), Punkt::mm(60, e)])
            .unwrap();
    }
    let s = Schaltung::neu(&p, &alle_netzlisten(&p));
    let mut z = Zustand::default();
    assert!(s.rechnen(&mut z, 0.0).warnungen.is_empty());
    z.betaetigt.insert("-S1".into());
    assert_eq!(s.rechnen(&mut z, 0.0).warnungen.len(), 1);
}
