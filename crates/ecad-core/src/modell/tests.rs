// Tests für modell.rs (ausgelagert, unverändert).

use super::*;

#[test]
fn pin_eigenschaften_alt_und_neu() {
    // Alte Datei ohne neue Felder: Standardwerte
    let alt: PinDef = serde_json::from_str(r#"{"nummer":"1","position":{"x":0,"y":0}}"#).unwrap();
    assert_eq!(alt.art, PinArt::Passiv);
    assert!(!alt.nummer_aus && !alt.name_zeigen);
    // Standardwerte werden nicht geschrieben (kleine Git-Diffs)
    assert_eq!(
        serde_json::to_string(&alt).unwrap(),
        r#"{"nummer":"1","position":{"x":0,"y":0}}"#
    );
    let neu = PinDef {
        art: PinArt::Versorgung,
        nummer_aus: true,
        ..alt
    };
    let text = serde_json::to_string(&neu).unwrap();
    assert!(text.contains(r#""art":"versorgung""#) && text.contains(r#""nummer_aus":true"#));
    assert_eq!(serde_json::from_str::<PinDef>(&text).unwrap(), neu);
}
use crate::geometrie::Drehung;

/// Einfaches Symbol mit zwei Pins links und rechts.
pub(super) fn zweipol(name: &str, kb: &str, a: &str, b: &str) -> SymbolDef {
    SymbolDef {
        name: name.into(),
        kennbuchstabe: kb.into(),
        art: SymbolArt::Allgemein,
        pins: vec![
            PinDef {
                nummer: a.into(),
                name: String::new(),
                position: Punkt::mm(-5, 0),
                ..Default::default()
            },
            PinDef {
                nummer: b.into(),
                name: String::new(),
                position: Punkt::mm(5, 0),
                ..Default::default()
            },
        ],
        grafik: Vec::new(),
        quelle: None,
        verbunden: Vec::new(),
        einpolig: false,
    }
}

/// Kleiner Plan: Schalter -S1 und Lampe -E1 mit einer Leitung.
pub(crate) fn schalter_lampe() -> (Projekt, Id) {
    let mut p = Projekt::neu("Test");
    p.symbol_hinzufuegen(zweipol("schliesser", "S", "13", "14"))
        .unwrap();
    p.symbol_hinzufuegen(zweipol("lampe", "E", "X1", "X2"))
        .unwrap();
    let blatt = p.blatt_anlegen("Blatt 1");
    p.bauteil_setzen(blatt, "schliesser", "-S1", Lage::bei(Punkt::mm(20, 20)))
        .unwrap();
    p.bauteil_setzen(blatt, "lampe", "-E1", Lage::bei(Punkt::mm(50, 20)))
        .unwrap();
    p.leitung_ziehen(blatt, &[Punkt::mm(25, 20), Punkt::mm(45, 20)])
        .unwrap();
    (p, blatt)
}

#[test]
fn kleinen_plan_bauen() {
    let (p, blatt) = schalter_lampe();
    let b = p.blatt(blatt).unwrap();
    assert_eq!(b.bauteile.len(), 2);
    assert_eq!(b.leitungen.len(), 1);
    let s1 = p.bauteil("-S1").unwrap();
    assert_eq!(p.pin_position(s1, "14"), Some(Punkt::mm(25, 20)));
    assert_eq!(p.pin_position(s1, "99"), None);
}

#[test]
fn blatt_nummern() {
    let (mut p, b1) = schalter_lampe();
    let b2 = p.blatt_anlegen("Blatt 2");
    assert_eq!(p.blatt_nummer(b1), Some(1));
    assert_eq!(p.blatt_nummer(b2), Some(2));
    assert_eq!(p.blatt_nummer(Id(999)), None);
}

#[test]
fn blaetter_blaettern_und_umbenennen() {
    let (mut p, b1) = schalter_lampe();
    let b2 = p.blatt_anlegen("Blatt 2");
    assert_eq!(p.nachbar_blatt(b1, 1), Some(b2));
    assert_eq!(p.nachbar_blatt(b2, -1), Some(b1));
    assert_eq!(p.nachbar_blatt(b1, -1), None);
    assert_eq!(p.nachbar_blatt(b2, 1), None);
    p.blatt_umbenennen(b2, "Steuerung").unwrap();
    assert_eq!(p.blatt(b2).unwrap().name, "Steuerung");
    assert_eq!(
        p.blatt_umbenennen(Id(999), "x"),
        Err(Fehler::BlattUnbekannt(Id(999)))
    );
}

#[test]
fn vorlage_je_blatt() {
    use crate::rahmen::Papier;
    let (mut p, b1) = schalter_lampe();
    let b2 = p.blatt_anlegen("Blatt 2");
    let a4 = Blattformat::neu(Papier::A4, false, 6, 8).unwrap();
    p.vorlage_setzen(b2, a4, false).unwrap();
    assert_eq!(p.format_von(b2), a4);
    assert_eq!(p.format_von(b1), Blattformat::a4_quer());
    // Für alle: Projekt-Vorlage ändert sich, eigene Vorlagen fallen weg
    p.vorlage_setzen(b1, a4, true).unwrap();
    assert_eq!(p.blattformat, a4);
    assert!(p.blaetter.iter().all(|b| b.vorlage.is_none()));
    // Gleiche Vorlage wie das Projekt wird nicht doppelt gespeichert
    p.vorlage_setzen(b2, a4, false).unwrap();
    assert!(p.blatt(b2).unwrap().vorlage.is_none());
}

#[test]
fn ids_sind_eindeutig() {
    let (p, blatt) = schalter_lampe();
    let b = p.blatt(blatt).unwrap();
    let mut ids: Vec<Id> = b.bauteile.iter().map(|t| t.id).collect();
    ids.extend(b.leitungen.iter().map(|l| l.id));
    ids.push(blatt);
    let anzahl = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), anzahl);
}

#[test]
fn gedrehter_pin() {
    let (mut p, blatt) = schalter_lampe();
    let mut lage = Lage::bei(Punkt::mm(0, 0));
    lage.drehung = Drehung::Grad90;
    p.bauteil_setzen(blatt, "lampe", "-E2", lage).unwrap();
    let e2 = p.bauteil("-E2").unwrap();
    assert_eq!(p.pin_position(e2, "X2"), Some(Punkt::mm(0, -5)));
}

#[test]
fn fehler_werden_erkannt() {
    let (mut p, blatt) = schalter_lampe();
    let lage = Lage::default();
    assert_eq!(
        p.bauteil_setzen(blatt, "gibtsnicht", "-X1", lage),
        Err(Fehler::SymbolUnbekannt("gibtsnicht".into()))
    );
    assert_eq!(
        p.bauteil_setzen(blatt, "lampe", "-E1", lage),
        Err(Fehler::KennzeichenDoppelt("-E1".into()))
    );
    assert_eq!(
        p.bauteil_setzen(Id(999), "lampe", "-E9", lage),
        Err(Fehler::BlattUnbekannt(Id(999)))
    );
    assert_eq!(
        p.leitung_ziehen(blatt, &[Punkt::mm(1, 1), Punkt::mm(1, 1)]),
        Err(Fehler::LeitungZuKurz)
    );
    assert_eq!(
        p.symbol_hinzufuegen(zweipol("lampe", "E", "1", "2")),
        Err(Fehler::SymbolDoppelt("lampe".into()))
    );
}

#[test]
fn pruefen_findet_fehler() {
    let (mut p, _) = schalter_lampe();
    assert!(p.pruefen().is_empty());
    // Von Hand "kaputt machen", wie es in einer geänderten Datei passieren kann.
    p.blaetter[0].bauteile[1].kennzeichen = "-S1".into();
    p.blaetter[0].bauteile[1].symbol = "schliesser".into(); // gleiche Pins 13/14
    p.blaetter[0].leitungen[0].id = Id(1);
    p.naechste_id = 3;
    let f = p.pruefen();
    assert!(f.contains(&Fehler::KennzeichenDoppelt("-S1".into())));
    assert!(f.contains(&Fehler::IdDoppelt(Id(1))));
    assert!(f.contains(&Fehler::IdZuGross(Id(3))));
}

#[test]
fn fehlertext_ist_deutsch() {
    let f = Fehler::KennzeichenDoppelt("-Q1".into());
    assert_eq!(f.to_string(), "Kennzeichen \"-Q1\" ist schon vergeben");
}

#[test]
fn schienen_setzen_und_loeschen() {
    let (mut p, blatt) = schalter_lampe();
    let id = p.schiene_setzen(blatt, "L1", Laenge::mm(30)).unwrap();
    let s = &p.blatt(blatt).unwrap().schienen[0];
    // über die ganze Breite des Zeichenbereichs
    let bereich = p.format_von(blatt).zeichenbereich();
    assert_eq!((s.von, s.bis), (bereich.min.x, bereich.max.x));
    assert_eq!(
        p.schiene_setzen(blatt, "L9", Laenge::mm(30)),
        Err(Fehler::PotenzialUnbekannt("L9".into()))
    );
    assert!(p.pruefen().is_empty());
    p.schiene_loeschen(blatt, id).unwrap();
    assert_eq!(
        p.schiene_loeschen(blatt, id),
        Err(Fehler::SchieneUnbekannt(id))
    );
}

#[test]
fn schienen_satz_drehstrom() {
    let (mut p, blatt) = schalter_lampe();
    p.schienen_satz(
        blatt,
        SchienenSatz::Drehstrom,
        Laenge::mm(20),
        Laenge::mm(240),
    )
    .unwrap();
    let lagen: Vec<(String, Laenge)> = p
        .blatt(blatt)
        .unwrap()
        .schienen
        .iter()
        .map(|s| (s.potenzial.clone(), s.y))
        .collect();
    let mm = |n: &str, y| (n.to_string(), Laenge::mm(y));
    assert_eq!(
        lagen,
        vec![
            mm("L1", 20),
            mm("L2", 25),
            mm("L3", 30),
            mm("N", 235),
            mm("PE", 240)
        ]
    );
}

#[test]
fn schienen_satz_ergaenzt_potenziale() {
    let (mut p, blatt) = schalter_lampe();
    p.potenziale.clear();
    let ids = p
        .schienen_satz_standard(blatt, SchienenSatz::Steuerspannung)
        .unwrap();
    assert_eq!(ids.len(), 2);
    assert!(p.potenzial("24V+").is_some());
    assert!(p.potenzial("L1").is_none());
    assert_eq!(
        p.potenzial_anlegen(Potenzial::standard()[5].clone()),
        Err(Fehler::PotenzialDoppelt("24V+".into()))
    );
}

#[test]
fn pruefen_findet_unbekanntes_potenzial() {
    let (mut p, blatt) = schalter_lampe();
    p.schiene_setzen(blatt, "N", Laenge::mm(30)).unwrap();
    p.potenziale.retain(|x| x.name != "N");
    assert_eq!(p.pruefen(), vec![Fehler::PotenzialUnbekannt("N".into())]);
}

#[test]
fn bauteile_bearbeiten() {
    let (mut p, _) = schalter_lampe();
    let s1 = p.bauteil("-S1").unwrap().id;
    p.bauteil_drehen(s1).unwrap();
    assert_eq!(p.bauteil_nach_id(s1).unwrap().lage.drehung, Drehung::Grad90);
    p.bauteil_verschieben(s1, Punkt::mm(40, 40)).unwrap();
    assert_eq!(
        p.bauteil_nach_id(s1).unwrap().lage.position,
        Punkt::mm(40, 40)
    );
    assert_eq!(p.naechstes_kennzeichen("S"), "-S2");
    assert_eq!(p.naechstes_kennzeichen("K"), "-K1");
    // -E1 hat andere Pins als -S1: darf gleich heißen (Geräteteil)
    let e1 = p.bauteil("-E1").unwrap().id;
    p.kennzeichen_aendern(e1, " -S1 ").unwrap();
    assert_eq!(p.kennzeichen_aendern(e1, ""), Err(Fehler::KennzeichenLeer));
    p.bauteil_loeschen(s1).unwrap();
    assert_eq!(p.bauteil_loeschen(s1), Err(Fehler::BauteilUnbekannt(s1)));
    let l = p.blaetter[0].leitungen[0].id;
    p.leitung_loeschen(l).unwrap();
    assert!(p.blaetter[0].leitungen.is_empty());
    assert_eq!(p.leitung_loeschen(l), Err(Fehler::LeitungUnbekannt(l)));
}

#[test]
fn kennzeichen_aendern_prueft_pins() {
    let (mut p, blatt) = schalter_lampe();
    let neu = p
        .bauteil_setzen(blatt, "schliesser", "-S2", Lage::bei(Punkt::mm(80, 20)))
        .unwrap();
    // -S1 hat schon 13/14
    assert_eq!(
        p.kennzeichen_aendern(neu, "-S1"),
        Err(Fehler::KennzeichenDoppelt("-S1".into()))
    );
    // sich selbst umbenennen ist ok
    p.kennzeichen_aendern(neu, "-S2").unwrap();
}

#[test]
fn artikel_wird_gespeichert() {
    let (mut p, blatt) = schalter_lampe();
    let id = p.blaetter[0].bauteile[0].id;
    let a = Artikel {
        bezeichnung: "Taster".into(),
        hersteller: "Beispiel GmbH".into(),
        artikelnummer: "BSP-1".into(),
        ..Artikel::default()
    };
    p.artikel_setzen(id, Some(a.clone())).unwrap();
    let text = serde_json::to_string(&p).unwrap();
    let zurueck: Projekt = serde_json::from_str(&text).unwrap();
    assert_eq!(zurueck.bauteil_nach_id(id).unwrap().artikel, Some(a));
    // Ohne Artikel steht nichts in der Datei
    p.artikel_setzen(id, None).unwrap();
    assert!(!serde_json::to_string(&p).unwrap().contains("artikel"));
    assert!(p.artikel_setzen(Id(9999), None).is_err());
    let _ = blatt;
}

#[test]
fn stromkreise_anlegen_umbenennen_loeschen() {
    let (mut p, _) = schalter_lampe();
    let id = p.blaetter[0].bauteile[0].id;
    assert_eq!(p.naechster_stromkreis(), "F1");
    p.stromkreis_anlegen(Stromkreis::neu("F1", "Licht"))
        .unwrap();
    assert_eq!(p.naechster_stromkreis(), "F2");
    assert_eq!(
        p.stromkreis_anlegen(Stromkreis::neu("F1", "x")),
        Err(Fehler::StromkreisDoppelt("F1".into()))
    );
    assert_eq!(
        p.stromkreis_anlegen(Stromkreis::neu(" ", "x")),
        Err(Fehler::StromkreisLeer)
    );
    p.stromkreis_zuordnen(id, Some("F1")).unwrap();
    assert!(p.stromkreis_zuordnen(id, Some("F9")).is_err());
    // Umbenennen nimmt die Bauteile mit
    p.stromkreis_aendern("F1", Stromkreis::neu("F7", "Licht"))
        .unwrap();
    assert_eq!(
        p.bauteil_nach_id(id).unwrap().stromkreis.as_deref(),
        Some("F7")
    );
    assert!(p.pruefen().is_empty());
    // Speichern und laden
    let text = serde_json::to_string(&p).unwrap();
    let zurueck: Projekt = serde_json::from_str(&text).unwrap();
    assert_eq!(zurueck, p);
    // Löschen entfernt die Zuordnung
    p.stromkreis_loeschen("F7").unwrap();
    assert_eq!(p.bauteil_nach_id(id).unwrap().stromkreis, None);
    assert!(p.stromkreis_loeschen("F7").is_err());
}

#[test]
fn pruefen_findet_unbekannten_stromkreis() {
    let (mut p, _) = schalter_lampe();
    p.blaetter[0].bauteile[0].stromkreis = Some("F5".into());
    assert_eq!(p.pruefen(), [Fehler::StromkreisUnbekannt("F5".into())]);
}

#[test]
fn symbol_ersetzen_zaehlt_bauteile() {
    let (mut p, _) = schalter_lampe();
    let mut s = p.symbole["schliesser"].clone();
    s.kennbuchstabe = "Q".into();
    assert_eq!(p.symbol_ersetzen(s).unwrap(), 1);
    assert_eq!(p.symbole["schliesser"].kennbuchstabe, "Q");
    let fremd = SymbolDef {
        name: "gibtsnicht".into(),
        ..p.symbole["schliesser"].clone()
    };
    assert!(p.symbol_ersetzen(fremd).is_err());
}

#[test]
fn raeume_anlegen_finden_loeschen() {
    let (mut p, blatt) = schalter_lampe();
    assert_eq!(p.naechster_raumname(blatt), "Raum 1");
    let gross = p
        .raum_anlegen(blatt, "Wohnung", Punkt::mm(20, 20), Punkt::mm(200, 150))
        .unwrap();
    let klein = p
        .raum_anlegen(blatt, "Bad", Punkt::mm(150, 100), Punkt::mm(200, 150))
        .unwrap();
    assert_eq!(p.raum_bei(blatt, Punkt::mm(160, 120)).unwrap().id, klein);
    assert_eq!(p.raum_bei(blatt, Punkt::mm(50, 50)).unwrap().id, gross);
    assert!(p.raum_bei(blatt, Punkt::mm(5, 5)).is_none());
    p.raum_mut(klein).unwrap().name = "Badezimmer".into();
    assert!(p.pruefen().is_empty());
    let text = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<Projekt>(&text).unwrap(), p);
    p.raum_loeschen(klein).unwrap();
    assert_eq!(p.raum_loeschen(klein), Err(Fehler::RaumUnbekannt(klein)));
}

/// Alle Strecken sind senkrecht oder waagerecht.
fn rechtwinklig(l: &Leitung) -> bool {
    l.strecken().all(|(a, b)| a.x == b.x || a.y == b.y)
}

#[test]
fn leitungen_wandern_mit() {
    let (mut p, b) = schalter_lampe();
    let e1 = p.bauteil("-E1").unwrap().id;
    // Lampe 20 mm nach unten: Leitung bekommt einen Knick
    p.bauteil_verschieben(e1, Punkt::mm(50, 40)).unwrap();
    let l = &p.blatt(b).unwrap().leitungen[0];
    assert_eq!(
        l.punkte,
        [Punkt::mm(25, 20), Punkt::mm(45, 20), Punkt::mm(45, 40)]
    );
    assert!(rechtwinklig(l));
    // Noch ein Stück nach rechts und zurück: bleibt verbunden und rechtwinklig
    p.bauteil_verschieben(e1, Punkt::mm(70, 40)).unwrap();
    let l = &p.blatt(b).unwrap().leitungen[0];
    assert_eq!(*l.punkte.last().unwrap(), Punkt::mm(65, 40));
    assert!(rechtwinklig(l), "{:?}", l.punkte);
    p.bauteil_verschieben(e1, Punkt::mm(50, 20)).unwrap();
    let l = &p.blatt(b).unwrap().leitungen[0];
    assert_eq!(l.punkte, [Punkt::mm(25, 20), Punkt::mm(45, 20)]);
    // Drehen: Leitung hängt danach am neuen Pin
    p.bauteil_drehen(e1).unwrap();
    let t = p.bauteil("-E1").unwrap().clone();
    let pins = [
        p.pin_position(&t, "X1").unwrap(),
        p.pin_position(&t, "X2").unwrap(),
    ];
    let l = &p.blatt(b).unwrap().leitungen[0];
    assert!(pins.contains(l.punkte.last().unwrap()), "{:?}", l.punkte);
    assert!(rechtwinklig(l));
    // Netz ist weiter verbunden
    let netze = crate::netzliste(&p, b).unwrap();
    assert!(netze.netz_von("-E1", "X1").is_some());
}

#[test]
fn vereinfachen_entfernt_gerade_punkte() {
    let v = super::bauteile::vereinfachen(&[
        Punkt::mm(0, 0),
        Punkt::mm(0, 0),
        Punkt::mm(5, 0),
        Punkt::mm(10, 0),
        Punkt::mm(10, 5),
    ]);
    assert_eq!(v, [Punkt::mm(0, 0), Punkt::mm(10, 0), Punkt::mm(10, 5)]);
}

#[test]
fn symbol_ersetzen_macht_plan_nicht_kaputt() {
    let (mut p, blatt) = schalter_lampe();
    // Kontakt mit Pin 1/2 gehört auch zu -S1 (hat 13/14)
    p.symbol_hinzufuegen(zweipol("zusatz", "S", "1", "2"))
        .unwrap();
    p.bauteil_setzen(blatt, "zusatz", "-S1", Lage::default())
        .unwrap();
    let vorher = p.clone();
    let e = p
        .symbol_ersetzen(zweipol("zusatz", "S", "13", "2"))
        .unwrap_err();
    assert!(e.to_string().contains("-S1:13"), "{e}");
    assert_eq!(p, vorher, "altes Symbol bleibt");
    // Passende Änderung geht weiter
    assert_eq!(p.symbol_ersetzen(zweipol("zusatz", "S", "3", "4")), Ok(1));
    assert!(p.pruefen().is_empty());
}

#[test]
fn doppelte_pin_nummer_im_symbol() {
    let (mut p, _) = schalter_lampe();
    let fehler = |name: &str| {
        Err(Fehler::PinDoppelt {
            symbol: name.into(),
            pin: "1".into(),
        })
    };
    assert_eq!(
        p.symbol_hinzufuegen(zweipol("x", "X", "1", "1")),
        fehler("x")
    );
    assert_eq!(
        p.symbol_ersetzen(zweipol("lampe", "E", "1", "1"))
            .map(|_| ()),
        fehler("lampe")
    );
}
