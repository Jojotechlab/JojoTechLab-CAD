// Tests für rahmen.rs (ausgelagert, unverändert).

use super::*;

#[test]
fn a3_passt_aufs_papier() {
    let f = Blattformat::a3_quer();
    let papier = f.papier();
    let rahmen = f.rahmen();
    assert!(papier.enthaelt(rahmen.min) && papier.enthaelt(rahmen.max));
    assert_eq!(f.zeichenbereich(), Rechteck::mm(17.5, 12.5, 407.5, 287.5));
    assert_eq!(rahmen, Rechteck::mm(10.0, 5.0, 407.5, 287.5));
}

#[test]
fn neue_vorlagen() {
    // A4 hoch mit 8 Spalten und 12 Zeilen
    let f = Blattformat::neu(Papier::A4, false, 8, 12).unwrap();
    assert_eq!((f.breite, f.hoehe), (Laenge::mm(210), Laenge::mm(297)));
    assert_eq!(f.spalten_breite, Laenge::mm_f(22.5)); // 180 / 8 = 22,5
    assert!(f.papier().enthaelt(f.rahmen().max));
    assert_eq!(f.feld_bei(f.zeichenbereich().max).unwrap().zeile, 'L');
    // Alle Formate quer mit Standard-Einteilung sind gültig und passen aufs Papier
    for papier in Papier::ALLE {
        let f = Blattformat::neu(papier, true, 12, 10).unwrap();
        assert!(f.papier().enthaelt(f.rahmen().max), "{}", papier.name());
    }
}

#[test]
fn ungueltige_vorlagen() {
    assert_eq!(
        Blattformat::neu(Papier::A3, true, 0, 10),
        Err(VorlageFehler::SpaltenAnzahl(0))
    );
    assert_eq!(
        Blattformat::neu(Papier::A3, true, 12, 27),
        Err(VorlageFehler::ZeilenAnzahl(27))
    );
    assert_eq!(
        Blattformat::neu(Papier::A4, true, 40, 10),
        Err(VorlageFehler::FeldZuKlein)
    );
    assert_eq!(
        VorlageFehler::ZeilenAnzahl(30).to_string(),
        "30 Zeilen geht nicht (erlaubt: 1 bis 26, A–Z)"
    );
}

#[test]
fn felder_finden() {
    let f = Blattformat::a3_quer();
    let feld = |x, y| f.feld_bei(Punkt::neu(Laenge::mm_f(x), Laenge::mm_f(y)));
    assert_eq!(
        feld(18.0, 13.0),
        Some(Feld {
            zeile: 'A',
            spalte: 1
        })
    );
    assert_eq!(
        feld(407.5, 287.5),
        Some(Feld {
            zeile: 'J',
            spalte: 12
        })
    );
    // Grenze zwischen Spalte 1 und 2 (x = 50 mm) gehört zu Spalte 2
    assert_eq!(
        feld(50.0, 50.0),
        Some(Feld {
            zeile: 'B',
            spalte: 2
        })
    );
    assert_eq!(feld(5.0, 50.0), None); // in der Randspalte
    assert_eq!(feld(100.0, 290.0), None); // unter dem Rahmen
}

#[test]
fn seitenverweis_text() {
    let feld = Feld {
        zeile: 'A',
        spalte: 1,
    };
    assert_eq!(seitenverweis(2, feld), "2.A1");
    assert_eq!(feld.to_string(), "A1");
}

#[test]
fn spalten_und_zeilen() {
    let f = Blattformat::a3_quer();
    assert!(f.spalte(0).is_none() && f.spalte(13).is_none());
    assert_eq!(f.spalte(12).unwrap().max.x, f.zeichenbereich().max.x);
    assert!(f.zeile(10).is_none());
    assert_eq!(f.zeile(9).unwrap().max.y, f.zeichenbereich().max.y);
    assert_eq!(Blattformat::zeilen_buchstabe(9), 'J');
}

#[test]
fn schriftfeld_zellen_passen() {
    let f = Blattformat::a3_quer();
    let gesamt = Schriftfeld::bereich(&f);
    let zellen = Schriftfeld::zellen(&f);
    assert_eq!(zellen.len(), 10);
    for (i, a) in zellen.iter().enumerate() {
        assert!(
            gesamt.enthaelt(a.bereich.min) && gesamt.enthaelt(a.bereich.max),
            "{}",
            a.ueberschrift
        );
        for b in &zellen[i + 1..] {
            assert!(
                !a.bereich.ueberlappt(&b.bereich),
                "{} / {}",
                a.ueberschrift,
                b.ueberschrift
            );
        }
    }
    // Fläche der Zellen = Fläche des Schriftfelds (keine Lücke)
    let flaeche =
        |r: &Rechteck| ((r.max.x.0 - r.min.x.0) as i128) * ((r.max.y.0 - r.min.y.0) as i128);
    let summe: i128 = zellen.iter().map(|z| flaeche(&z.bereich)).sum();
    assert_eq!(summe, flaeche(&gesamt));
}

#[test]
fn schriftfeld_text_mit_variablen() {
    use crate::variablen::Kontext;
    let s = Schriftfeld {
        titel: "Wendeschaltung".into(),
        erstellt_durch: "Jojo".into(),
        dokumentenart: "Blatt {blatt} von {blaetter}".into(),
        sachnummer: "{titel}-01".into(),
        ..Default::default()
    };
    let k = Kontext {
        blatt: 2,
        blaetter: 9,
        titel: s.titel.clone(),
        ..Default::default()
    };
    let leer = Default::default();
    assert_eq!(s.text(SchriftfeldInhalt::ErstelltDurch, &k, &leer), "Jojo");
    assert_eq!(s.text(SchriftfeldInhalt::Blatt, &k, &leer), "2");
    assert_eq!(
        s.text(SchriftfeldInhalt::Dokumentenart, &k, &leer),
        "Blatt 2 von 9"
    );
    assert_eq!(
        s.text(SchriftfeldInhalt::Sachnummer, &k, &leer),
        "Wendeschaltung-01"
    );
}

#[test]
fn mitgelieferte_vorlagen_sind_gueltig() {
    let liste = Vorlage::mitgeliefert();
    assert!(liste.len() >= 4);
    for v in &liste {
        let f = v.format().unwrap_or_else(|e| panic!("{}: {e}", v.name));
        assert!(f.papier().enthaelt(f.rahmen().max), "{}", v.name);
    }
    assert_eq!(liste[0].format().unwrap(), Blattformat::a3_quer());
}

#[test]
fn a4_quer_hat_wenig_weissen_rand() {
    // Jojos Test: A4 quer 8 × 6 hatte rechts 19,5 mm und unten 17,5 mm Rand
    let f = Blattformat::neu(Papier::A4, true, 8, 6).unwrap();
    let z = f.zeichenbereich();
    let rechts = (f.breite - z.max.x).als_mm();
    let unten = (f.hoehe - z.max.y).als_mm();
    assert_eq!(f.spalten_breite, Laenge::mm(33)); // 267 / 8 = 33,375 → 33
    assert!(rechts <= 16.0, "rechts {rechts} mm");
    assert!(unten <= 12.0, "unten {unten} mm");
}

#[test]
fn neue_projekte_sind_a4_quer_alte_dateien_a3() {
    // Neu: A4 quer, 8 Spalten × 6 Zeilen
    let p = crate::Projekt::neu("Neu");
    assert_eq!(p.blattformat, Blattformat::a4_quer());
    assert_eq!(p.blattformat.papier, Papier::A4);
    assert!(p.blattformat.quer);
    assert_eq!((p.blattformat.spalten, p.blattformat.zeilen), (8, 6));
    // Alte Datei ohne Blattformat: bleibt A3 quer (so wurde sie gezeichnet)
    assert_eq!(Blattformat::default(), Blattformat::a3_quer());
}
