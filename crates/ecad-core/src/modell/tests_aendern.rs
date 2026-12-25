//! Tests: Ändern darf den Plan nie still verfälschen
//! (Verschieben, Umbenennen, Blattformat).

use super::tests::zweipol;
use super::*;
use crate::{netzliste, rahmen::Papier};

/// -E1 bei (50|20), -E2 bei (100|20), beide mit eigener Leitung.
/// Pins liegen 5 mm links und rechts der Mitte.
fn zwei_lampen() -> (Projekt, Id, Id, Id) {
    let mut p = Projekt::neu("Test");
    p.symbol_hinzufuegen(zweipol("lampe", "E", "1", "2"))
        .unwrap();
    let b = p.blatt_anlegen("1");
    let e1 = p
        .bauteil_setzen(b, "lampe", "-E1", Lage::bei(Punkt::mm(50, 20)))
        .unwrap();
    let e2 = p
        .bauteil_setzen(b, "lampe", "-E2", Lage::bei(Punkt::mm(100, 20)))
        .unwrap();
    (p, b, e1, e2)
}

fn pin(p: &Projekt, k: &str, nr: &str) -> Punkt {
    p.pin_position(p.bauteil(k).unwrap(), nr).unwrap()
}

#[test]
fn vorbeischieben_nimmt_nichts_mit() {
    let (mut p, b, e1, _) = zwei_lampen();
    let ende = pin(&p, "-E2", "2");
    let fremd = p
        .leitung_ziehen(b, &[ende, ende + Punkt::mm(0, 40)])
        .unwrap();
    // Freies Leitungsende ohne Bauteil, liegt auch auf dem Weg
    let frei = p
        .leitung_ziehen(b, &[Punkt::mm(75, 20), Punkt::mm(75, 60)])
        .unwrap();
    let vorher = p.blatt(b).unwrap().leitungen.clone();
    let mut v = p.verschiebung(e1).unwrap();
    for x in 50..=160 {
        p.bauteil_ziehen(&mut v, Punkt::mm(x, 20)).unwrap();
    }
    assert_eq!(p.blatt(b).unwrap().leitungen, vorher, "{fremd} {frei}");
    // Auch in einzelnen, abgeschlossenen Schritten bleibt die Leitung bei -E2
    for x in (50..160).rev() {
        p.bauteil_verschieben(e1, Punkt::mm(x, 20)).unwrap();
        assert_eq!(p.leitung_mut(fremd).unwrap().punkte[0], ende);
    }
}

#[test]
fn ziehen_ueber_nachbar_behaelt_leitung() {
    let (mut p, b, e1, _) = zwei_lampen();
    let (von, bis) = (pin(&p, "-E1", "2"), pin(&p, "-E2", "1"));
    p.leitung_ziehen(b, &[von, bis]).unwrap();
    let mut v = p.verschiebung(e1).unwrap();
    // Pin auf Pin: Leitung hätte Länge 0 und fällt weg, Verbindung bleibt
    p.bauteil_ziehen(&mut v, Punkt::mm(50, 20) + (bis - von))
        .unwrap();
    assert!(p.blatt(b).unwrap().leitungen.is_empty());
    assert_eq!(v.weggefallen(), 1);
    let n = netzliste(&p, b).unwrap();
    assert_eq!(n.netz_von("-E1", "2"), n.netz_von("-E2", "1"));
    assert!(n.netz_von("-E1", "2").is_some());
    // Weiterziehen: Leitung ist wieder da
    p.bauteil_ziehen(&mut v, Punkt::mm(50, 60)).unwrap();
    assert_eq!(p.blatt(b).unwrap().leitungen.len(), 1);
    let n = netzliste(&p, b).unwrap();
    assert_eq!(n.netz_von("-E1", "2"), n.netz_von("-E2", "1"));
}

#[test]
fn verbindungspunkt_auf_leitung_bleibt() {
    let (mut p, b, e1, _) = zwei_lampen();
    let von = pin(&p, "-E1", "2");
    // Abzweig: Leitung von -E1 endet mitten auf der Leitung von -E2
    let quer = von + Punkt::mm(0, 30);
    p.leitung_ziehen(b, &[quer - Punkt::mm(20, 0), quer + Punkt::mm(50, 0)])
        .unwrap();
    p.leitung_ziehen(b, &[quer + Punkt::mm(50, 0), pin(&p, "-E2", "1")])
        .unwrap();
    p.leitung_ziehen(b, &[von, quer]).unwrap();
    let vorher = p.verbindungen(b);
    p.bauteil_verschieben(e1, Punkt::mm(50, 50)).unwrap();
    assert_eq!(p.verbindungen(b), vorher);
}

#[test]
fn drehen_beim_ziehen() {
    let (mut p, b, e1, _) = zwei_lampen();
    let von = pin(&p, "-E1", "2");
    p.leitung_ziehen(b, &[von, von + Punkt::mm(0, 40)]).unwrap();
    let mut v = p.verschiebung(e1).unwrap();
    p.bauteil_ziehen(&mut v, Punkt::mm(60, 20)).unwrap();
    p.bauteil_drehen(e1).unwrap();
    p.bauteil_ziehen(&mut v, Punkt::mm(70, 20)).unwrap();
    let l = &p.blatt(b).unwrap().leitungen[0];
    assert_eq!(l.punkte[0], pin(&p, "-E1", "2"));
}

#[test]
fn umbenennen_nimmt_einbau_und_kabel_mit() {
    let (mut p, b, e1, _) = zwei_lampen();
    p.symbol_hinzufuegen(zweipol("zusatz", "E", "3", "4"))
        .unwrap();
    let zusatz = p
        .bauteil_setzen(b, "zusatz", "-E1", Lage::default())
        .unwrap();
    p.platten
        .push(crate::aufbau::Montageplatte::leer("P", 600, 800));
    p.platten[0].geraete.push(crate::aufbau::Einbau {
        kennzeichen: "-E1".into(),
        ..Default::default()
    });
    p.kabel.push(Kabel {
        kennzeichen: "-W1".into(),
        nach: "-E1".into(),
        ..Default::default()
    });
    // Erst ein Teil: das Gerät -E1 gibt es noch
    p.kennzeichen_aendern(e1, "-E7").unwrap();
    assert!(p.platten[0].einbau("-E1").is_some());
    p.kennzeichen_aendern(zusatz, "-E7").unwrap();
    assert!(p.platten[0].einbau("-E7").is_some());
    assert_eq!(p.kabel[0].nach, "-E7");
}

/// A3-Blatt mit Drehstrom-Schienen und einer Leitung an N.
fn a3_blatt(pin_y: i64) -> (Projekt, Id) {
    let mut p = Projekt::neu("Test");
    p.blattformat = Blattformat::neu(Papier::A3, true, 12, 10).unwrap();
    p.symbol_hinzufuegen(zweipol("lampe", "E", "1", "2"))
        .unwrap();
    let b = p.blatt_anlegen("1");
    p.schienen_satz_standard(b, SchienenSatz::Drehstrom)
        .unwrap();
    p.bauteil_setzen(b, "lampe", "-E1", Lage::bei(Punkt::mm(100, pin_y)))
        .unwrap();
    let von = pin(&p, "-E1", "2");
    let n = p.blatt(b).unwrap().schienen[3].y;
    p.leitung_ziehen(b, &[von, Punkt::neu(von.x, n)]).unwrap();
    (p, b)
}

#[test]
fn a3_auf_a4_nimmt_schienen_mit() {
    let (mut p, b) = a3_blatt(100);
    let vorher = p.verbindungen(b);
    assert_eq!(vorher.len(), 1, "{vorher:?}");
    p.vorlage_setzen(b, Blattformat::a4_quer(), true).unwrap();
    assert_eq!(p.schienen_ausserhalb(b), 0, "{:?}", p.blatt(b));
    assert_eq!(p.verbindungen(b), vorher);
    let r = p.format_von(b).zeichenbereich();
    let blatt = p.blatt(b).unwrap();
    for s in &blatt.schienen {
        assert_eq!((s.von, s.bis), (r.min.x, r.max.x));
    }
    // N und PE behalten ihren Abstand
    assert_eq!(blatt.schienen[4].y - blatt.schienen[3].y, SCHIENEN_ABSTAND);
    // Zurück auf A3: wieder ganze Breite
    p.vorlage_setzen(b, Blattformat::neu(Papier::A3, true, 12, 10).unwrap(), true)
        .unwrap();
    let r = p.format_von(b).zeichenbereich();
    assert_eq!(p.blatt(b).unwrap().schienen[0].bis, r.max.x);
    assert_eq!(p.verbindungen(b), vorher);
}

#[test]
fn a3_auf_a4_zieht_nichts_durch_bauteile() {
    // Bauteil liegt selbst unter dem A4-Rand: N würde darüber springen
    let (mut p, b) = a3_blatt(222);
    let vorher = p.verbindungen(b);
    let y = p.blatt(b).unwrap().schienen[3].y;
    p.vorlage_setzen(b, Blattformat::a4_quer(), true).unwrap();
    assert_eq!(p.verbindungen(b), vorher);
    assert_eq!(p.blatt(b).unwrap().schienen[3].y, y);
    assert!(p.schienen_ausserhalb(b) > 0);
}
