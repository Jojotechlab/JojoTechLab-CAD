// Tests: ein Gerät im Grundriss und im Stromlaufplan (siehe ansichten.rs).

use std::collections::BTreeSet;

use super::*;
use crate::geraete::{Geraete, querverweis};
use crate::netze::netzliste;

fn symbol(name: &str, art: SymbolArt, pins: &[&str]) -> SymbolDef {
    let pin = |(i, n): (usize, &&str)| PinDef {
        nummer: n.to_string(),
        position: Punkt::mm(5 * i as i64, -5),
        ..Default::default()
    };
    SymbolDef {
        name: name.into(),
        kennbuchstabe: "X".into(),
        art,
        pins: pins.iter().enumerate().map(pin).collect(),
        grafik: Vec::new(),
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

fn bei(x: i64, y: i64) -> Lage {
    Lage::bei(Punkt::mm(x, y))
}

/// Zwei leere Blätter: Grundriss und Stromlaufplan, Stromkreise F1 und F2.
fn plan() -> (Projekt, Id, Id) {
    let mut p = Projekt::neu("Haus");
    for s in [
        symbol("steckdose", SymbolArt::Allgemein, &["1"]),
        symbol("abzweigdose", SymbolArt::Allgemein, &["1", "2", "3", "4"]),
        symbol("dose_3polig", SymbolArt::Allgemein, &["L", "N", "PE"]),
        symbol("kontakt", SymbolArt::Schliesser, &["L", "1"]),
        symbol("hilfskontakt", SymbolArt::Schliesser, &["13", "14"]),
        symbol("spule", SymbolArt::Spule, &["A1", "A2"]),
        symbol("klemme", SymbolArt::Klemme, &["1", "2"]),
        symbol("weiter", SymbolArt::Unterbrechung, &["1"]),
    ] {
        p.symbol_hinzufuegen(s).unwrap();
    }
    for name in ["F1", "F2"] {
        let kreis = Stromkreis {
            name: name.into(),
            ..Default::default()
        };
        p.stromkreis_anlegen(kreis).unwrap();
    }
    let grundriss = p.blatt_anlegen("Grundriss");
    let plan = p.blatt_anlegen("Stromlaufplan");
    (p, grundriss, plan)
}

fn namen(teile: &[&Bauteil]) -> Vec<String> {
    teile.iter().map(|t| t.kennzeichen.clone()).collect()
}

fn name(p: &Projekt, id: Id) -> &str {
    &p.bauteil_nach_id(id).unwrap().kennzeichen
}

fn kreis(p: &Projekt, id: Id) -> Option<&str> {
    p.bauteil_nach_id(id).unwrap().stromkreis.as_deref()
}

#[test]
fn gleicher_anschluss_ist_je_ansicht_erlaubt() {
    let (mut p, g, s) = plan();
    p.bauteil_setzen(g, "steckdose", "-S3", bei(20, 20))
        .unwrap();
    assert!(!p.anschluss_in_beiden_ansichten());
    // "-S3:1" gibt es jetzt einpolig und mehrpolig
    p.bauteil_setzen(s, "kontakt", "-S3", bei(50, 50)).unwrap();
    assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
    assert!(p.anschluss_in_beiden_ansichten());
    // In der gleichen Ansicht bleibt doppelt ein Fehler
    for (blatt, symbol) in [(g, "steckdose"), (s, "kontakt")] {
        assert_eq!(
            p.bauteil_setzen(blatt, symbol, "-S3", bei(90, 90)),
            Err(Fehler::KennzeichenDoppelt("-S3".into()))
        );
    }
    // Auch eine Datei mit so einem Fehler fällt auf
    let mut t = p.blaetter[0].bauteile[0].clone();
    t.id = p.neue_id();
    p.blaetter[0].bauteile.push(t);
    assert_eq!(p.pruefen(), [Fehler::KennzeichenDoppelt("-S3".into())]);
}

#[test]
fn alte_haus_symbole_werden_erkannt() {
    let mut s = symbol("steckdose", SymbolArt::Allgemein, &["1"]);
    s.einpolig_nachtragen();
    assert!(s.einpolig);
    // Umgebaute und fremde Symbole bleiben, wie sie sind
    for (name, pins) in [
        ("steckdose", &["L", "N", "PE"][..]),
        ("abzweigdose", &["1", "2"][..]),
        ("lampe", &["1"][..]),
    ] {
        let mut s = symbol(name, SymbolArt::Allgemein, pins);
        s.einpolig_nachtragen();
        assert!(!s.einpolig, "{name}");
    }
    // Der Vermerk steht nur bei einpoligen Symbolen in der Datei
    let text = |p: &Projekt, n: &str| serde_json::to_string(&p.symbole[n]).unwrap();
    let (p, _, _) = plan();
    assert!(text(&p, "steckdose").contains("\"einpolig\":true"));
    assert!(!text(&p, "kontakt").contains("einpolig"));
}

#[test]
fn gegenstuecke_in_beide_richtungen() {
    let (mut p, g, s) = plan();
    let dose = p
        .bauteil_setzen(g, "abzweigdose", "-X2", bei(20, 20))
        .unwrap();
    let frei = p
        .bauteil_setzen(g, "steckdose", "-X9", bei(60, 20))
        .unwrap();
    let k1 = p.bauteil_setzen(s, "klemme", "-X2:1", bei(20, 50)).unwrap();
    p.bauteil_setzen(s, "klemme", "-X2:2", bei(30, 50)).unwrap();
    p.bauteil_setzen(s, "klemme", "-X22:1", bei(40, 50))
        .unwrap();
    // Unterbrechungspunkt heißt zufällig gleich: kein Gerät
    let weiter = p.bauteil_setzen(s, "weiter", "-X2", bei(80, 50)).unwrap();
    assert_eq!(namen(&p.gegenstuecke(dose)), ["-X2:1", "-X2:2"]);
    assert_eq!(namen(&p.gegenstuecke(k1)), ["-X2"]);
    assert!(p.gegenstuecke(frei).is_empty());
    assert!(p.gegenstuecke(weiter).is_empty());
    // Das Verzeichnis antwortet genauso
    let v = Geraete::neu(&p);
    for t in p.blaetter.iter().flat_map(|b| &b.bauteile) {
        let teile: Vec<&Bauteil> = v.gegenstuecke(t.id).iter().map(|(_, t)| *t).collect();
        assert_eq!(teile, p.gegenstuecke(t.id), "{}", t.kennzeichen);
    }
    assert!(v.gegenstuecke(Id(999)).is_empty());
}

#[test]
fn umbenennen_nimmt_das_gegenstueck_mit() {
    let (mut p, g, s) = plan();
    let dose = p
        .bauteil_setzen(g, "abzweigdose", "-X2", bei(20, 20))
        .unwrap();
    let k1 = p.bauteil_setzen(s, "klemme", "-X2:1", bei(20, 50)).unwrap();
    let k2 = p.bauteil_setzen(s, "klemme", "-X2:2", bei(30, 50)).unwrap();
    // Vom Grundriss aus: alle Klemmen gehen mit und behalten ihre Nummer
    let u = p.kennzeichen_aendern_verknuepft(dose, " -X7 ").unwrap();
    assert_eq!((u.mitgegangen, u.nummern), (2, None));
    assert_eq!((name(&p, k1), name(&p, k2)), ("-X7:1", "-X7:2"));
    // Eine Klemme von zweien wechselt nur die Leiste
    let u = p.kennzeichen_aendern_verknuepft(k1, "-X8:1").unwrap();
    assert_eq!(u.mitgegangen, 0);
    assert_eq!(name(&p, dose), "-X7");
    // Die letzte nimmt die Dose mit
    let u = p.kennzeichen_aendern_verknuepft(k2, "-X9:5").unwrap();
    assert_eq!(u.mitgegangen, 1);
    assert_eq!(name(&p, dose), "-X9");
}

#[test]
fn umbenennen_geht_ganz_oder_gar_nicht() {
    let (mut p, g, s) = plan();
    let schalter = p
        .bauteil_setzen(g, "steckdose", "-S3", bei(20, 20))
        .unwrap();
    let kontakt = p.bauteil_setzen(s, "kontakt", "-S3", bei(20, 50)).unwrap();
    // -S4 gibt es nur im Stromlaufplan: Dort wäre "L" doppelt
    p.bauteil_setzen(s, "kontakt", "-S4", bei(60, 50)).unwrap();
    let vorher = p.clone();
    assert_eq!(
        p.kennzeichen_aendern_verknuepft(schalter, "-S4"),
        Err(Fehler::KennzeichenDoppelt("-S4".into()))
    );
    assert_eq!(
        p.kennzeichen_aendern_verknuepft(kontakt, " "),
        Err(Fehler::KennzeichenLeer)
    );
    assert_eq!(p, vorher);
    // Nur das eine Teil umbenennen: verknüpft den Schalter mit -S4
    p.kennzeichen_aendern(schalter, "-S4").unwrap();
    assert_eq!(namen(&p.gegenstuecke(schalter)), ["-S4"]);
    assert!(p.gegenstuecke(kontakt).is_empty());
    // Ohne Grundriss ist es das normale Umbenennen
    let u = p.kennzeichen_aendern_verknuepft(kontakt, "-S5").unwrap();
    assert_eq!(u, Umbenannt::default());
}

#[test]
fn stromkreis_gilt_fuer_das_ganze_geraet() {
    let (mut p, g, s) = plan();
    let gr = p
        .bauteil_setzen(g, "steckdose", "-X3", bei(20, 20))
        .unwrap();
    p.stromkreis_zuordnen(gr, Some("F1")).unwrap();
    // Beim Einsetzen übernehmen
    let sp = p
        .bauteil_setzen(s, "dose_3polig", "-X3", bei(20, 50))
        .unwrap();
    assert_eq!(kreis(&p, sp), Some("F1"));
    // Ändern geht in beide Richtungen
    p.stromkreis_zuordnen(sp, Some("F2")).unwrap();
    assert_eq!(kreis(&p, gr), Some("F2"));
    p.stromkreis_zuordnen(gr, None).unwrap();
    assert_eq!((kreis(&p, gr), kreis(&p, sp)), (None, None));
    // Beim Umbenennen verknüpft: Der Stromkreis kommt vom Gegenstück
    let neu = p
        .bauteil_setzen(s, "dose_3polig", "-X4", bei(60, 50))
        .unwrap();
    p.stromkreis_zuordnen(neu, Some("F1")).unwrap();
    let gr4 = p
        .bauteil_setzen(g, "steckdose", "-X5", bei(60, 20))
        .unwrap();
    p.kennzeichen_aendern(gr4, "-X4").unwrap();
    assert_eq!(kreis(&p, gr4), Some("F1"));
    // Klemmen haben keinen Stromkreis
    let dose = p
        .bauteil_setzen(g, "abzweigdose", "-X8", bei(90, 20))
        .unwrap();
    let klemme = p.bauteil_setzen(s, "klemme", "-X8:1", bei(90, 50)).unwrap();
    p.stromkreis_zuordnen(dose, Some("F1")).unwrap();
    assert_eq!(kreis(&p, klemme), None);
    assert_eq!(
        p.stromkreis_zuordnen(dose, Some("F9")),
        Err(Fehler::StromkreisUnbekannt("F9".into()))
    );
}

#[test]
fn verschiedene_stromkreise_bleiben_stehen() {
    let (mut p, g, s) = plan();
    let gr = p
        .bauteil_setzen(g, "steckdose", "-X3", bei(20, 20))
        .unwrap();
    let sp = p
        .bauteil_setzen(s, "dose_3polig", "-X4", bei(20, 50))
        .unwrap();
    p.stromkreis_zuordnen(gr, Some("F1")).unwrap();
    p.stromkreis_zuordnen(sp, Some("F2")).unwrap();
    p.kennzeichen_aendern(sp, "-X3").unwrap();
    assert_eq!((kreis(&p, gr), kreis(&p, sp)), (Some("F1"), Some("F2")));
    p.stromkreis_zuordnen(gr, None).unwrap();
    assert_eq!(kreis(&p, sp), Some("F2"));
}

#[test]
fn querverweis_zeigt_auf_die_andere_ansicht() {
    let (mut p, g, s) = plan();
    let gr = p
        .bauteil_setzen(g, "steckdose", "-X3", bei(60, 80))
        .unwrap();
    assert_eq!(querverweis(&p, gr), "");
    let sp = p
        .bauteil_setzen(s, "dose_3polig", "-X3", bei(200, 50))
        .unwrap();
    let (hin, zurueck) = (querverweis(&p, gr), querverweis(&p, sp));
    assert!(hin.starts_with("2."), "{hin}");
    assert!(zurueck.starts_with("1."), "{zurueck}");
    // Von Hand und ausblenden wie bei jedem Querverweis
    p.querverweis_setzen(gr, Some("siehe Plan 7".into()))
        .unwrap();
    assert_eq!(querverweis(&p, gr), "siehe Plan 7");
    p.querverweis_setzen(gr, Some("-".into())).unwrap();
    assert_eq!(querverweis(&p, gr), "");
}

#[test]
fn querverweis_bei_schuetz_und_dose() {
    let (mut p, g, s) = plan();
    // Stromstoßschalter: im Grundriss ein Symbol, im Plan Spule und Kontakt
    let gr = p
        .bauteil_setzen(g, "steckdose", "-K1", bei(60, 80))
        .unwrap();
    let spule = p.bauteil_setzen(s, "spule", "-K1", bei(60, 50)).unwrap();
    let kontakt = p
        .bauteil_setzen(s, "hilfskontakt", "-K1", bei(200, 50))
        .unwrap();
    let v = Geraete::neu(&p);
    let ort = |id: Id| v.querverweis(id);
    // Kontakt zeigt weiter zur Spule, die Spule zum Grundriss
    assert!(ort(kontakt).starts_with("2."), "{}", ort(kontakt));
    assert!(ort(spule).starts_with("1."), "{}", ort(spule));
    assert_eq!(ort(gr).matches("2.").count(), 2, "{}", ort(gr));
    assert_eq!(v.kontaktspiegel(spule).len(), 1);
    // Dose mit vielen Klemmen: zwei Orte und "…", an den Klemmen selbst nichts
    let dose = p
        .bauteil_setzen(g, "abzweigdose", "-X2", bei(20, 20))
        .unwrap();
    let mut klemme = p.blaetter[0].id;
    for (n, x) in [30, 100, 160, 220].into_iter().enumerate() {
        let name = format!("-X2:{}", n + 1);
        klemme = p.bauteil_setzen(s, "klemme", name, bei(x, 120)).unwrap();
    }
    assert!(
        querverweis(&p, dose).ends_with(" …"),
        "{}",
        querverweis(&p, dose)
    );
    assert_eq!(querverweis(&p, dose).matches("2.").count(), 2);
    assert_eq!(querverweis(&p, klemme), "");
}

#[test]
fn symbol_umstellen_prueft_doppelte() {
    let (mut p, g, s) = plan();
    p.symbol_hinzufuegen(symbol("eigen", SymbolArt::Allgemein, &["1"]))
        .unwrap();
    p.bauteil_setzen(g, "steckdose", "-X3", bei(20, 20))
        .unwrap();
    p.bauteil_setzen(s, "eigen", "-X3", bei(20, 50)).unwrap();
    // Einpolig stünde "-X3:1" zweimal im Grundriss
    let mut neu = p.symbole["eigen"].clone();
    neu.einpolig = true;
    let vorher = p.clone();
    assert!(matches!(
        p.symbol_ersetzen(neu),
        Err(Fehler::SymbolPasstNicht { .. })
    ));
    assert_eq!(p, vorher);
}

#[test]
fn ausschneiden_behaelt_den_namen() {
    let (mut p, g, s) = plan();
    let gr = p
        .bauteil_setzen(g, "steckdose", "-S3", bei(20, 20))
        .unwrap();
    p.bauteil_setzen(s, "kontakt", "-S3", bei(20, 50)).unwrap();
    let raster = Laenge::mm_f(2.5);
    let mut teil = p.teilplan(g, &BTreeSet::from([gr]), raster);
    // Kopieren: neues Gerät
    let kopie = p.teilplan_einfuegen(g, &teil, Punkt::mm(80, 80)).unwrap();
    assert_eq!(name(&p, *kopie.first().unwrap()), "-S1");
    // Ausschneiden und auf einem anderen Blatt einfügen: bleibt verknüpft
    p.bauteil_loeschen(gr).unwrap();
    teil.ausgeschnitten = true;
    let og = p.blatt_anlegen("Obergeschoss");
    let neu = p.teilplan_einfuegen(og, &teil, Punkt::mm(20, 20)).unwrap();
    let neu = *neu.first().unwrap();
    assert_eq!(name(&p, neu), "-S3");
    assert_eq!(namen(&p.gegenstuecke(neu)), ["-S3"]);
}

#[test]
fn beide_ansichten_auf_einem_blatt() {
    let (mut p, g, _) = plan();
    p.bauteil_setzen(g, "steckdose", "-S3", bei(20, 20))
        .unwrap();
    p.bauteil_setzen(g, "kontakt", "-S3", bei(100, 20)).unwrap();
    p.leitung_ziehen(g, &[Punkt::mm(20, 15), Punkt::mm(20, 5)])
        .unwrap();
    p.leitung_ziehen(g, &[Punkt::mm(105, 15), Punkt::mm(105, 5)])
        .unwrap();
    let n = netzliste(&p, g).unwrap();
    // "-S3:1" ist der Kontakt, der Grundriss heißt "Leitung"
    assert_eq!(n.netz_von("-S3", "1").unwrap().leitungen.len(), 1);
    let leitung = n.netz_von("-S3", "Leitung").unwrap();
    assert_ne!(leitung, n.netz_von("-S3", "1").unwrap());
    assert_eq!(n.offene_pins.len(), 1);
}

#[test]
fn stueckliste_zaehlt_das_geraet_einmal() {
    let (mut p, g, s) = plan();
    // Stromlaufplan zuerst: Der Name kommt trotzdem aus dem Grundriss
    p.blaetter.reverse();
    for (n, x) in [("-X3", 20), ("-X4", 60)] {
        p.bauteil_setzen(g, "steckdose", n, bei(x, 20)).unwrap();
    }
    p.bauteil_setzen(s, "dose_3polig", "-X3", bei(20, 50))
        .unwrap();
    let liste = crate::stueckliste::stueckliste(&p);
    assert_eq!(liste.len(), 1, "{liste:?}");
    assert_eq!((liste[0].menge, liste[0].symbol.as_str()), (2, "steckdose"));
    assert_eq!(liste[0].blaetter, [1, 2]);
}
