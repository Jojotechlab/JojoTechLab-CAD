//! Tests der Bauteil-Datenbank.

use super::*;

fn db() -> Datenbank {
    let db = Datenbank::im_speicher().unwrap();
    db.beispiel_fuellen().unwrap();
    db
}

#[test]
fn beispiel_ist_drin() {
    let db = db();
    let (symbole, bauteile) = db.anzahl().unwrap();
    assert_eq!(symbole, crate::grundsymbole().len());
    assert_eq!(bauteile, 9);
    // Zweites Füllen legt nichts doppelt an
    db.beispiel_fuellen().unwrap();
    assert_eq!(db.anzahl().unwrap().1, 9);
}

#[test]
fn symbol_hin_und_zurueck() {
    let db = db();
    let spule = db.symbol("spule").unwrap().unwrap();
    assert_eq!(
        spule,
        crate::grundsymbole()
            .into_iter()
            .find(|s| s.name == "spule")
            .unwrap()
    );
    assert!(db.symbol("gibtsnicht").unwrap().is_none());
    assert!(db.symbolnamen().unwrap().contains(&"motor".to_string()));
}

#[test]
fn suche_mit_umlauten_und_mehreren_woertern() {
    let db = db();
    let treffer = db.suchen("SCHÜTZ 24").unwrap();
    assert_eq!(treffer.len(), 1);
    assert_eq!(treffer[0].artikelnummer, "BSP-SCH-24");
    assert_eq!(db.suchen("hilfsschalter").unwrap().len(), 2);
    assert_eq!(db.suchen("").unwrap().len(), 9);
    assert!(db.suchen("gibt es nicht").unwrap().is_empty());
}

#[test]
fn speichern_aendern_loeschen() {
    let db = db();
    let mut e = Eintrag {
        bezeichnung: "Relais 230 V".into(),
        hersteller: "Beispiel GmbH".into(),
        artikelnummer: "BSP-REL-230".into(),
        kennbuchstabe: "K".into(),
        symbol: "spule".into(),
        ..Eintrag::default()
    };
    let id = db.bauteil_speichern(&e).unwrap();
    e.id = Some(id);
    e.beschreibung = "Steckrelais".into();
    assert_eq!(db.bauteil_speichern(&e).unwrap(), id);
    assert_eq!(db.bauteil(id).unwrap().unwrap().beschreibung, "Steckrelais");
    assert!(db.bauteil_loeschen(id).unwrap());
    assert!(!db.bauteil_loeschen(id).unwrap());
}

#[test]
fn fehler_werden_erkannt() {
    let db = db();
    let mut e = Eintrag {
        bezeichnung: "Doppelt".into(),
        hersteller: "Beispiel GmbH".into(),
        artikelnummer: "BSP-LA-E27".into(),
        ..Eintrag::default()
    };
    assert!(matches!(
        db.bauteil_speichern(&e),
        Err(DbFehler::ArtikelDoppelt(_))
    ));
    // Ohne Artikelnummer darf es mehrere geben
    e.artikelnummer.clear();
    db.bauteil_speichern(&e).unwrap();
    db.bauteil_speichern(&e).unwrap();
    e.symbol = "fehlt".into();
    assert!(matches!(
        db.bauteil_speichern(&e),
        Err(DbFehler::SymbolFehlt(_))
    ));
    e.bezeichnung = " ".into();
    assert!(matches!(
        db.bauteil_speichern(&e),
        Err(DbFehler::BezeichnungLeer)
    ));
}

#[test]
fn datei_bleibt_erhalten() {
    let pfad = std::env::temp_dir().join(format!("ecad-db-test-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&pfad);
    Datenbank::oeffnen(&pfad)
        .unwrap()
        .beispiel_fuellen()
        .unwrap();
    let db = Datenbank::oeffnen(&pfad).unwrap();
    assert_eq!(db.anzahl().unwrap().1, 9);
    drop(db);
    let _ = std::fs::remove_file(&pfad);
}

#[test]
fn symbol_loeschen_nur_wenn_frei() {
    let db = db();
    // "spule" gehört zum Beispiel-Schütz
    assert!(matches!(
        db.symbol_loeschen("spule"),
        Err(DbFehler::SymbolBenutzt(_, 1))
    ));
    let mut s = db.symbol("spule").unwrap().unwrap();
    s.name = "meine_spule".into();
    db.symbol_speichern(&s).unwrap();
    assert!(db.symbol_loeschen("meine_spule").unwrap());
    assert!(!db.symbol_loeschen("meine_spule").unwrap());
}
