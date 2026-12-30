//! Tests für `plan_bearbeiten`.

use super::*;
use serde_json::json;
use std::path::PathBuf;

/// Leerer Plan mit einem Blatt in einem eigenen Ordner.
fn plan(name: &str) -> (Pfade, PathBuf) {
    let o = std::env::temp_dir().join(format!("ecad-zeichnen-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).unwrap();
    let mut p = Projekt::neu("Test");
    p.blatt_anlegen("Licht");
    ecad_format::speichern(&p, o.join("p.json")).unwrap();
    (Pfade::mit_ordner(&o), o.join("p.json"))
}

fn tun(pfade: &Pfade, aktionen: Value) -> Ergebnis {
    ausfuehren(&json!({"datei": "p.json", "aktionen": aktionen}), pfade).unwrap()
}

#[test]
fn lichtschaltung_zeichnen() {
    let (pf, pfad) = plan("licht");
    let e = tun(
        &pf,
        json!([
            {"tun": "schiene_setzen", "blatt": 1, "potenzial": "L1", "y": 30},
            {"tun": "schiene_setzen", "blatt": 1, "potenzial": "N", "y": 150},
            {"tun": "bauteil_setzen", "blatt": 1, "symbol": "schliesser", "x": 60, "y": 80},
            {"tun": "bauteil_setzen", "blatt": "Licht", "symbol": "lampe", "kennzeichen": "-E1", "x": 60, "y": 110, "wert": "8 W"},
            {"tun": "leitung_ziehen", "blatt": 1, "von": {"schiene": "L1"}, "nach": "-S1:13"},
            {"tun": "leitung_ziehen", "blatt": 1, "von": "-S1:14", "nach": "-E1:X1"},
            {"tun": "leitung_ziehen", "blatt": 1, "von": "-E1:X2", "nach": {"schiene": "N"}}
        ]),
    );
    assert!(!e.fehler, "{}", e.text);
    assert!(e.text.contains("-S1 (schliesser) gesetzt"), "{}", e.text);
    let p = ecad_format::laden(&pfad).unwrap();
    let gelesen = crate::lesen::blatt(&p, 1).unwrap();
    assert_eq!(gelesen["bauteile"][1]["wert"], "8 W");
    assert!(gelesen["bauteile"][0].get("wert").is_none());
    // Symbole aus der Bibliothek wurden übernommen
    assert!(p.symbole.contains_key("lampe"));
    let netze = ecad_core::netzliste(&p, p.blaetter[0].id).unwrap();
    let l1 = netze.netz_von("-S1", "13").unwrap();
    assert!(l1.potenziale.contains(&"L1".to_string()), "{l1:?}");
    let mitte = netze.netz_von("-S1", "14").unwrap();
    assert!(mitte.anschluesse.iter().any(|a| a.kennzeichen == "-E1"));
    let n = netze.netz_von("-E1", "X2").unwrap();
    assert!(n.potenziale.contains(&"N".to_string()));
}

#[test]
fn fehler_speichert_nichts() {
    let (pf, pfad) = plan("fehler");
    let vorher = std::fs::read_to_string(&pfad).unwrap();
    let e = tun(
        &pf,
        json!([
            {"tun": "bauteil_setzen", "blatt": 1, "symbol": "spule", "x": 50, "y": 50},
            {"tun": "leitung_ziehen", "blatt": 1, "von": "-K1:A1", "nach": "-K9:A1"}
        ]),
    );
    assert!(e.fehler);
    assert!(e.text.contains("Aktion 2"), "{}", e.text);
    assert_eq!(std::fs::read_to_string(&pfad).unwrap(), vorher);
    // Unbekanntes Symbol, unbekannte Aktion, falsches Blatt
    for a in [
        json!({"tun": "bauteil_setzen", "symbol": "gibtsnicht", "x": 1, "y": 1}),
        json!({"tun": "zaubern"}),
        json!({"tun": "schiene_setzen", "blatt": 7, "potenzial": "L1", "y": 30}),
    ] {
        assert!(tun(&pf, json!([a])).fehler);
    }
}

#[test]
fn probe_verschieben_loeschen() {
    let (pf, pfad) = plan("probe");
    let setzen = json!([{"tun": "bauteil_setzen", "symbol": "spule", "x": 50, "y": 50}]);
    let e = ausfuehren(
        &json!({"datei": "p.json", "aktionen": setzen, "probe": true}),
        &pf,
    )
    .unwrap();
    assert!(!e.fehler && e.text.contains("PROBE"));
    assert!(
        ecad_format::laden(&pfad).unwrap().blaetter[0]
            .bauteile
            .is_empty()
    );
    assert!(!tun(&pf, setzen).fehler);
    let e = tun(
        &pf,
        json!([
            {"tun": "bauteil_verschieben", "kennzeichen": "-K1", "x": 70, "y": 50},
            {"tun": "bauteil_drehen", "kennzeichen": "-K1"},
            {"tun": "bauteil_spiegeln", "kennzeichen": "-K1"},
            {"tun": "bauteil_spiegeln", "kennzeichen": "-K1", "richtung": "hoch"},
            {"tun": "leitung_ziehen", "von": [20, 20], "nach": [40, 40]},
            {"tun": "leitung_loeschen", "bei": [20, 30]},
            {"tun": "blatt_anlegen", "name": "Steuerung"}
        ]),
    );
    assert!(!e.fehler, "{}", e.text);
    let p = ecad_format::laden(&pfad).unwrap();
    assert_eq!(p.blaetter[0].bauteile[0].lage.position.x.als_mm(), 70.0);
    assert!(p.blaetter[0].leitungen.is_empty());
    assert_eq!(p.blaetter.len(), 2);
    assert!(
        !tun(
            &pf,
            json!([{"tun": "bauteil_loeschen", "kennzeichen": "-K1"}])
        )
        .fehler
    );
}

#[test]
fn ausgeschaltet_heisst_nur_lesen() {
    let (pf, pfad) = plan("sperre");
    ecad_format::mcp_sperre::setzen(&pfad, false).unwrap();
    let r = ausfuehren(
        &json!({"datei": "p.json", "aktionen": [{"tun": "blatt_anlegen", "name": "x"}]}),
        &pf,
    );
    assert!(r.unwrap_err().contains("ausgeschaltet"));
    ecad_format::mcp_sperre::setzen(&pfad, true).unwrap();
    assert!(!tun(&pf, json!([{"tun": "blatt_anlegen", "name": "x"}])).fehler);
}
