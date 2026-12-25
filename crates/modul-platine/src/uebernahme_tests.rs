//! Tests für Übernahme, Netze und Luftlinien (mit dem Bastel-Beispielblatt).

use ecad_core::{Footprint, Projekt};

use crate::{grundfootprints, luftlinien, uebernehmen};

/// Eingebaute Footprints als Bibliothek.
fn bibliothek(name: &str) -> Option<Footprint> {
    grundfootprints().into_iter().find(|f| f.name == name)
}

/// Projekt nur mit dem Bastelblatt: Batterie, Taster, Widerstand, LED.
fn bastel() -> Projekt {
    let mut p = Projekt::neu("Test");
    modul_haus::bastel::beispiel_blatt(&mut p).unwrap();
    p
}

#[test]
fn bastelschaltung_kommt_auf_die_platine() {
    let mut p = bastel();
    let b = uebernehmen(&mut p, &bibliothek);
    let platine = p.platine.as_ref().unwrap();
    assert_eq!(platine.teile.len(), 4, "{b:?}");
    assert_eq!(b.neu.len(), 4);
    assert!(b.ohne_footprint.is_empty());
    // Ein Stromkreis mit 4 Teilen = 4 Netze
    assert_eq!(b.netze, 4);
    // LED: Kathode auf Pad 1, Anode auf Pad 2, beide mit Netz
    let led = platine
        .teile
        .iter()
        .find(|t| t.footprint == "LED-5mm")
        .unwrap();
    assert_eq!(led.netze.len(), 2);
    // Neue Teile liegen auf der Platine
    let (a, c) = platine.umriss;
    for t in &platine.teile {
        let pos = t.lage.position;
        assert!(pos.x > a.x && pos.x < c.x && pos.y > a.y && pos.y < c.y);
    }
}

#[test]
fn netznamen_ohne_verwechslung_mit_n() {
    let mut p = bastel();
    uebernehmen(&mut p, &bibliothek);
    for name in p.platine.unwrap().netze().keys() {
        assert!(name.starts_with("Netz("), "{name}");
    }
}

#[test]
fn luftlinien_verbinden_jedes_netz() {
    let mut p = bastel();
    uebernehmen(&mut p, &bibliothek);
    let platine = p.platine.unwrap();
    let linien = luftlinien(&platine);
    // Jedes Netz hat 2 Pads → genau eine Linie pro Netz
    assert_eq!(linien.len(), platine.netze().len());
    for l in &linien {
        assert_ne!(l.von, l.nach);
    }
}

#[test]
fn zweite_uebernahme_behaelt_position() {
    let mut p = bastel();
    uebernehmen(&mut p, &bibliothek);
    // Von Hand verschieben
    let neu_pos = ecad_core::Punkt::mm(50, 40);
    p.platine.as_mut().unwrap().teile[0].lage.position = neu_pos;
    let k = p.platine.as_ref().unwrap().teile[0].kennzeichen.clone();
    let b = uebernehmen(&mut p, &bibliothek);
    assert!(b.neu.is_empty() && b.entfernt.is_empty() && b.geaendert.is_empty());
    assert_eq!(
        p.platine.as_ref().unwrap().teil(&k).unwrap().lage.position,
        neu_pos
    );
}

#[test]
fn geloeschtes_teil_wird_entfernt_und_neues_kommt_dazu() {
    let mut p = bastel();
    uebernehmen(&mut p, &bibliothek);
    // Widerstand löschen, neuen Widerstand setzen
    let blatt = p.blaetter[0].id;
    let r = p.blaetter[0]
        .bauteile
        .iter()
        .find(|b| b.symbol == "widerstand")
        .unwrap()
        .clone();
    p.bauteil_loeschen(r.id).unwrap();
    let lage = ecad_core::Lage::bei(ecad_core::Punkt::mm(150, 80));
    p.bauteil_setzen(blatt, "widerstand", "-R9", lage).unwrap();
    let b = uebernehmen(&mut p, &bibliothek);
    assert_eq!(b.entfernt, vec![r.kennzeichen]);
    assert_eq!(b.neu, vec!["-R9"]);
    // Neues Teil kommt unter die Platine (Platine hatte schon Teile)
    let platine = p.platine.unwrap();
    let r9 = platine.teil("-R9").unwrap();
    assert!(r9.lage.position.y > platine.umriss.1.y);
    // -R9 ist nicht verbunden: keine Netze an den Pads
    assert!(r9.netze.is_empty());
}

#[test]
fn footprint_aus_dem_artikel_hat_vorrang() {
    let mut p = bastel();
    let id = p.blaetter[0]
        .bauteile
        .iter()
        .find(|b| b.symbol == "widerstand")
        .unwrap()
        .id;
    let artikel = ecad_core::Artikel {
        bezeichnung: "R SMD".into(),
        footprint: "SMD-0805".into(),
        ..Default::default()
    };
    p.artikel_setzen(id, Some(artikel)).unwrap();
    let b = uebernehmen(&mut p, &bibliothek);
    let platine = p.platine.unwrap();
    assert!(platine.teile.iter().any(|t| t.footprint == "SMD-0805"));
    // Nur die anderen 3 nutzen den Standard-Vorschlag
    assert_eq!(b.standard.len(), 3);
    // Unbekannter Footprint: Teil fehlt, Hinweis
    let mut p2 = bastel();
    let id2 = p2.blaetter[0].bauteile[0].id;
    let falsch = ecad_core::Artikel {
        footprint: "gibtsnicht".into(),
        ..Default::default()
    };
    p2.artikel_setzen(id2, Some(falsch)).unwrap();
    let b2 = uebernehmen(&mut p2, &bibliothek);
    assert_eq!(b2.ohne_footprint.len(), 1);
    assert!(b2.hinweise.iter().any(|h| h.contains("gibtsnicht")));
}

#[test]
fn eigene_anschlussnummer_behaelt_das_pad() {
    let mut p = bastel();
    let led = p.blaetter[0]
        .bauteile
        .iter()
        .find(|b| b.symbol == "led")
        .unwrap()
        .clone();
    let artikel = ecad_core::Artikel {
        bezeichnung: "LED".into(),
        footprint: "LED-5mm".into(),
        pinbelegung: [("K", "1"), ("A", "2")]
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .into(),
        ..Default::default()
    };
    p.artikel_setzen(led.id, Some(artikel)).unwrap();
    let mut vergleich = p.clone();
    uebernehmen(&mut vergleich, &bibliothek);
    p.anschluesse_setzen(led.id, &[("K".to_string(), "9".to_string())].into())
        .unwrap();
    let b = uebernehmen(&mut p, &bibliothek);
    assert!(!b.hinweise.iter().any(|h| h.contains("Pin 9")), "{b:?}");
    // Beide Pads verbunden wie vorher
    let pads = |p: &Projekt| -> Vec<String> {
        let t = p.platine.as_ref().unwrap().teil(&led.kennzeichen).unwrap();
        t.netze.keys().cloned().collect()
    };
    assert_eq!(pads(&p), pads(&vergleich));
    assert_eq!(pads(&p).len(), 2);
}
