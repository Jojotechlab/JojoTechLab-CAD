//! Ganzer Weg: Datei → Datenbank → Suche. Alle Artikel sind ausgedacht.

use super::*;

fn ordner(name: &str) -> std::path::PathBuf {
    let o = std::env::temp_dir().join(format!("ecad-cli-kat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&o);
    std::fs::create_dir_all(&o).unwrap();
    o
}

fn ecad(args: &[&str]) -> crate::Ausgabe {
    crate::ausfuehren(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

const CSV: &str = "Artikelnummer;Bezeichnung;Hersteller;ETIM-Klasse;Polzahl;Symbol\n\
    S-24;Leistungsgerät 24 V DC;Muster AG;EC000066;;\n\
    LS-1;Automat B16;Muster AG;EC000042;1;\n\
    LS-2;Automat B16;Muster AG;EC000042;2;\n\
    FI-3;Schalter 40 A;Muster AG;EC000003;3;\n\
    Z-1;Hilfsschalter für Schütz;Muster AG;;;\n\
    L-1;Lampe;Muster AG;;;lampe\n\
    L-2;Lampe;Muster AG;;;gibtsnicht\n\
    ;ohne Nummer;Muster AG;;;\n";

#[test]
fn import_schlaegt_symbole_vor() {
    let o = ordner("symbole");
    let datei = o.join("teile.csv");
    std::fs::write(&datei, CSV).unwrap();
    let db = Datenbank::im_speicher().unwrap();
    db.beispiel_fuellen().unwrap();
    let b = importieren(&db, &datei, &Optionen::default(), &mut |_, _| true).unwrap();
    assert_eq!((b.zahlen.neu, b.mit_symbol, b.ohne_nummer), (7, 4, 1));
    assert!(b.text().contains("gibtsnicht"), "{}", b.text());
    let teil = |n: &str| db.suchen(n).unwrap().remove(0);
    assert_eq!(
        (
            teil("S24").symbol.as_str(),
            teil("S24").kennbuchstabe.as_str()
        ),
        ("spule", "K")
    );
    assert_eq!(teil("LS1").symbol, "ls_1polig");
    assert_eq!(teil("LS2").symbol, "ls_2polig");
    // Für einen dreipoligen FI gibt es kein Symbol, der Buchstabe ist klar
    assert_eq!(teil("FI3").symbol, "");
    assert_eq!(teil("FI3").kennbuchstabe, "F");
    assert_eq!(teil("L1").symbol, "lampe");
    // Das vorgeschlagene Symbol liegt wirklich in der Datenbank
    assert!(db.symbol("ls_1polig").unwrap().is_some());
}

#[test]
fn abbruch_speichert_nichts() {
    let o = ordner("abbruch");
    let datei = o.join("viele.csv");
    let mut text = String::from("Artikelnummer;Bezeichnung;Hersteller\n");
    (0..1000).for_each(|i| text.push_str(&format!("{i};Teil;M\n")));
    std::fs::write(&datei, text).unwrap();
    let db = Datenbank::im_speicher().unwrap();
    let r = importieren(&db, &datei, &Optionen::default(), &mut |n, _| n < 600);
    assert!(r.unwrap_err().contains("abgebrochen"));
    assert_eq!(db.anzahl().unwrap().1, 0);
}

#[test]
fn befehle() {
    let o = ordner("befehle");
    let db = o.join("bauteile.db").display().to_string();
    let datei = o.join("teile.csv");
    std::fs::write(&datei, "Artikelnummer;Bezeichnung\nX-9;Schütz 24 V\n").unwrap();
    let datei = datei.display().to_string();
    assert_ne!(
        ecad(&["db-katalog", &db, &datei]).code,
        0,
        "Datenbank fehlt"
    );
    assert_eq!(ecad(&["db-neu", &db]).code, 0);
    // Hersteller steht nicht in der Datei: muss angegeben werden
    let a = ecad(&["db-katalog", &db, &datei]);
    assert!(a.code != 0 && a.text.contains("Hersteller"), "{}", a.text);
    assert_ne!(
        ecad(&["--probe", "db-katalog", &db, &datei, "Muster"]).code,
        0
    );
    let a = ecad(&["db-katalog", &db, &datei, "Muster"]);
    assert!(a.code == 0 && a.text.contains("1 neu"), "{}", a.text);
    let a = ecad(&["db-suchen", &db, "x9"]);
    assert!(a.text.contains("Schütz 24 V") && a.text.contains("1 Treffer"));
    let liste: Value = serde_json::from_str(&ecad(&["--json", "db-kataloge", &db]).text).unwrap();
    assert_eq!(liste[0]["artikel"], 1);
    let id = liste[0]["id"].to_string();
    assert_eq!(ecad(&["db-katalog-loeschen", &db, &id]).code, 0);
    assert_ne!(ecad(&["db-katalog-loeschen", &db, &id]).code, 0);
    assert!(ecad(&["db-suchen", &db, "x9"]).text.contains("0 Treffer"));
}
