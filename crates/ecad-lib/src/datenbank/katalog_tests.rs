//! Tests für Suche und Hersteller-Kataloge. Alle Artikel sind ausgedacht.

use super::*;

fn artikel(nummer: &str, bezeichnung: &str) -> Eintrag {
    Eintrag {
        bezeichnung: bezeichnung.into(),
        hersteller: "Muster AG".into(),
        artikelnummer: nummer.into(),
        ..Eintrag::default()
    }
}

fn importieren(db: &Datenbank, name: &str, liste: &[Eintrag]) -> ImportErgebnis {
    let mut i = db.katalog_beginnen(name, "CSV", "test.csv").unwrap();
    for e in liste {
        i.artikel(e).unwrap();
    }
    i.fertig().unwrap()
}

fn db() -> Datenbank {
    let db = Datenbank::im_speicher().unwrap();
    db.beispiel_fuellen().unwrap();
    db
}

#[test]
fn suchform_macht_schreibweisen_gleich() {
    for (a, b) in [
        ("SCHÜTZ", "schuetz"),
        ("Spule 24 V DC", "spule 24v dc"),
        ("2,5 mm²", "2.5mm²"),
        ("Straße", "STRASSE"),
    ] {
        assert_eq!(suchform(a), suchform(b));
    }
    // Buchstaben, die keine Einheit sind, bleiben getrennt
    assert_eq!(suchform("2 Stück"), "2 stueck");
}

#[test]
fn suche_findet_nummer_mit_und_ohne_striche() {
    let db = db();
    let mut e = artikel("3AB-15.1 X", "Schütz, Spule 24 V DC");
    e.merkmale.push(Merkmal {
        name: "Bemessungsstrom".into(),
        wert: "7".into(),
        einheit: "A".into(),
    });
    importieren(&db, "K", &[e]);
    for text in [
        "3ab-15.1",
        "3AB151X",
        "schuetz 24v muster",
        "bemessungsstrom 7A",
    ] {
        let t = db.suchen(text).unwrap();
        assert_eq!(t.len(), 1, "{text}");
        assert_eq!(t[0].artikelnummer, "3AB-15.1 X");
    }
    // Zeichen mit Sonderbedeutung in SQL sind normaler Text
    for text in ["%", "_", "' OR 1=1 --", "\""] {
        assert!(db.suchen(text).unwrap().is_empty(), "{text}");
    }
}

#[test]
fn reihenfolge_grenze_und_filter() {
    let db = db();
    let mut liste: Vec<Eintrag> = (0..50)
        .map(|i| artikel(&format!("Q{i:03}"), "Lampe rot"))
        .collect();
    liste.push(artikel("LAMPE-1", "Zubehör"));
    liste[0].symbol = "lampe".into();
    importieren(&db, "K", &liste);
    let mut s = Suche {
        text: "lampe".into(),
        grenze: 5,
        ..Suche::default()
    };
    let t = db.suchen_mit(&s).unwrap();
    assert_eq!((t.liste.len(), t.gesamt), (5, 52));
    assert_eq!(t.liste[0].artikelnummer, "LAMPE-1", "Nummer zuerst");
    assert_eq!(t.liste[1].artikelnummer, "BSP-LA-E27", "dann eigene");
    s.hersteller = "Muster AG".into();
    assert_eq!(db.suchen_mit(&s).unwrap().gesamt, 51);
    s.nur_mit_symbol = true;
    assert_eq!(db.suchen_mit(&s).unwrap().gesamt, 1);
    assert_eq!(db.hersteller().unwrap(), ["Beispiel GmbH", "Muster AG"]);
}

#[test]
fn zweiter_import_aktualisiert_und_achtet_handarbeit() {
    let db = db();
    let mut a = artikel("A1", "alt");
    a.symbol = "spule".into();
    let b = artikel("B1", "alt");
    let r = importieren(&db, "K", &[a.clone(), b.clone()]);
    assert_eq!((r.neu, r.aktualisiert, r.eigene), (2, 0, 0));
    // Von Hand: A1 bekommt ein anderes Symbol
    let mut hand = db.suchen("A1").unwrap().remove(0);
    hand.symbol = "lampe".into();
    db.bauteil_speichern(&hand).unwrap();
    // Neuer Stand des Katalogs
    (a.bezeichnung, a.symbol) = ("neu".into(), "motor".into());
    let mut b = b;
    (b.bezeichnung, b.symbol) = ("neu".into(), "motor".into());
    let r = importieren(&db, "K", &[a, b]);
    assert_eq!((r.neu, r.aktualisiert, r.eigene), (0, 2, 0));
    let sieh = |n: &str| db.suchen(n).unwrap().remove(0);
    assert_eq!(
        (sieh("A1").bezeichnung.as_str(), sieh("A1").symbol.as_str()),
        ("neu", "lampe")
    );
    assert_eq!(sieh("B1").symbol, "motor");
    assert_eq!(db.kataloge().unwrap().len(), 1);
}

#[test]
fn eigene_bauteile_bleiben() {
    let db = db();
    let vorher = db.suchen("BSP-LA-E27").unwrap();
    let mut e = artikel("BSP-LA-E27", "Überschrieben?");
    e.hersteller = "Beispiel GmbH".into();
    let r = importieren(&db, "K", &[e]);
    assert_eq!(r.eigene, 1);
    assert_eq!(db.suchen("BSP-LA-E27").unwrap(), vorher);
    // Löschen des Katalogs lässt eigene Teile auch stehen
    let k = db.kataloge().unwrap().remove(0);
    assert_eq!(db.katalog_loeschen(k.id).unwrap(), 0);
    assert_eq!(db.anzahl().unwrap().1, 9);
}

#[test]
fn abbruch_nimmt_alles_zurueck() {
    let db = db();
    let mut i = db.katalog_beginnen("K", "CSV", "").unwrap();
    i.artikel(&artikel("A1", "Teil")).unwrap();
    assert!(i.artikel(&artikel("", "ohne Nummer")).is_err());
    drop(i);
    assert_eq!(db.anzahl().unwrap().1, 9);
    assert!(db.kataloge().unwrap().is_empty());
}

#[test]
fn katalog_loeschen_entfernt_nur_seine_artikel() {
    let db = db();
    importieren(&db, "K1", &[artikel("A1", "eins")]);
    importieren(&db, "K2", &[artikel("A2", "zwei")]);
    let k = db.kataloge().unwrap();
    assert_eq!((k[0].name.as_str(), k[0].artikel), ("K1", 1));
    assert_eq!(db.katalog_loeschen(k[0].id).unwrap(), 1);
    assert!(db.suchen("A1").unwrap().is_empty());
    assert_eq!(db.suchen("A2").unwrap().len(), 1);
}

/// Datei aus Version 1 und 2 (vor den Katalogen): Teile bleiben und sind suchbar.
#[test]
fn alte_datei_wird_umgebaut() {
    for version in [1, 2] {
        let v = Connection::open_in_memory().unwrap();
        v.execute_batch(
            "CREATE TABLE symbole (name TEXT PRIMARY KEY, daten TEXT NOT NULL);
             CREATE TABLE bauteile (id INTEGER PRIMARY KEY, bezeichnung TEXT NOT NULL,
                hersteller TEXT NOT NULL DEFAULT '', artikelnummer TEXT NOT NULL DEFAULT '',
                kennbuchstabe TEXT NOT NULL DEFAULT '', symbol TEXT NOT NULL DEFAULT '',
                footprint TEXT NOT NULL DEFAULT '', datenblatt TEXT NOT NULL DEFAULT '',
                beschreibung TEXT NOT NULL DEFAULT '');
             INSERT INTO bauteile (bezeichnung, artikelnummer) VALUES ('Schütz 24 V', 'S-1');",
        )
        .unwrap();
        if version == 2 {
            v.execute_batch("ALTER TABLE bauteile ADD COLUMN pinbelegung TEXT NOT NULL DEFAULT ''")
                .unwrap();
        }
        v.pragma_update(None, "user_version", version).unwrap();
        let db = Datenbank::einrichten(v).unwrap();
        let t = db.suchen("schuetz 24v").unwrap();
        assert_eq!(t.len(), 1, "Version {version}");
        assert_eq!(t[0].katalog, None, "gilt als eigenes Bauteil");
        let neu: i64 = db
            .verbindung
            .query_row("PRAGMA user_version", [], |z| z.get(0))
            .unwrap();
        assert_eq!(neu, DB_VERSION);
    }
}
