use super::*;
use ecad_core::{Lage, SchienenSatz};

/// Blatt 1: Drehstrom-Schienen, Spule -K1, Unterbrechung U1.
/// Blatt 2: Drehstrom-Schienen, Kontakt -K1 13/14, Unterbrechung U1 und U2 (allein).
fn projekt() -> (Projekt, [Id; 2]) {
    let mut p = Projekt::neu("Test");
    crate::symbole_hinzufuegen(&mut p);
    let b1 = p.blatt_anlegen("Eins");
    let b2 = p.blatt_anlegen("Zwei");
    p.schienen_satz_standard(b1, SchienenSatz::Drehstrom)
        .unwrap();
    p.schienen_satz_standard(b2, SchienenSatz::Drehstrom)
        .unwrap();
    let bei = |x, y| Lage::bei(Punkt::mm(x, y));
    p.bauteil_setzen(b1, "spule", "-K1", bei(100, 150)).unwrap();
    p.bauteil_setzen(b1, "unterbrechung", "U1", bei(200, 150))
        .unwrap();
    p.bauteil_setzen(b2, "schliesser", "-K1", bei(100, 150))
        .unwrap();
    p.bauteil_setzen(b2, "unterbrechung", "U1", bei(50, 150))
        .unwrap();
    p.bauteil_setzen(b2, "unterbrechung", "U2", bei(300, 150))
        .unwrap();
    (p, [b1, b2])
}

fn zeile<'a>(l: &'a [Querverweis], art: VerweisArt, name: &str, blatt: usize) -> &'a Querverweis {
    l.iter()
        .find(|q| q.art == art && q.name == name && q.blatt == blatt)
        .unwrap_or_else(|| panic!("{name} auf Blatt {blatt} fehlt"))
}

#[test]
fn unterbrechung_zeigt_auf_partner() {
    let (p, _) = projekt();
    let l = uebersicht(&p);
    let u1a = zeile(&l, VerweisArt::Unterbrechung, "U1", 1);
    let u1b = zeile(&l, VerweisArt::Unterbrechung, "U1", 2);
    assert_eq!(u1a.auto, u1b.ort);
    assert_eq!(u1b.auto, u1a.ort);
    assert_eq!(u1a.stand, Stand::Auto);
    let u2 = zeile(&l, VerweisArt::Unterbrechung, "U2", 2);
    assert_eq!(u2.stand, Stand::Fehlt);
    let befunde = pruefen(&p);
    assert_eq!(befunde.len(), 1, "{befunde:?}");
    assert!(befunde[0].1.contains("U2"));
}

#[test]
fn gleicher_name_mehrfach_erlaubt_und_verbunden() {
    let (mut p, [b1, b2]) = projekt();
    // Dritter U1 geht auch (kein "Kennzeichen doppelt")
    p.bauteil_setzen(b1, "unterbrechung", "U1", Lage::bei(Punkt::mm(250, 150)))
        .unwrap();
    assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
    // Leitung an U1 auf Blatt 2: Netz heißt U1 und ist über Blätter verbunden
    p.leitung_ziehen(b2, &[Punkt::mm(50, 145), Punkt::mm(50, 120)])
        .unwrap();
    let netze = ecad_core::netzliste(&p, b2).unwrap();
    assert!(netze.netze.iter().any(|n| n.name == "U1"));
    let alle = ecad_core::potenzial_anschluesse(&p);
    let blaetter: Vec<usize> = alle["U1"].iter().map(|(b, _)| *b).collect();
    assert!(
        blaetter.contains(&1) && blaetter.contains(&2),
        "{blaetter:?}"
    );
    // Kein Gerät: nicht in Stückliste und BMK-Prüfung
    let st = ecad_core::stueckliste::stueckliste(&p);
    assert!(st.iter().all(|z| !z.kennzeichen.iter().any(|k| k == "U1")));
    assert!(crate::bmk::pruefen(&p).is_empty());
    // Umbenennen auf einen vorhandenen Namen ist erlaubt
    let u2 = p.bauteil("U2").unwrap().id;
    p.kennzeichen_aendern(u2, "U1").unwrap();
    assert!(pruefen(&p).is_empty());
}

#[test]
fn hand_eintrag_abweichend_und_zuruecksetzen() {
    let (mut p, [_, b2]) = projekt();
    let k = p.blatt(b2).unwrap().bauteile[0].id;
    let auto = zeile(&uebersicht(&p), VerweisArt::Kontakt, "-K1", 2)
        .auto
        .clone();
    assert!(auto.starts_with("1."), "{auto}");
    // Gleich wie Automatik = "von Hand", anders = "weicht ab"
    p.querverweis_setzen(k, Some(auto.clone())).unwrap();
    assert_eq!(
        zeile(&uebersicht(&p), VerweisArt::Kontakt, "-K1", 2).stand,
        Stand::Hand
    );
    p.querverweis_setzen(k, Some("9.J9".into())).unwrap();
    let q = zeile(&uebersicht(&p), VerweisArt::Kontakt, "-K1", 2).clone();
    assert_eq!(q.stand, Stand::Abweichend);
    assert_eq!(q.angezeigt, "9.J9");
    assert!(pruefen(&p).iter().any(|(_, t)| t.contains("veraltet")));
    // Schiene ausblenden: bleibt beim Zurücksetzen nur abweichender Einträge
    p.blaetter[0].schienen[0].verweis_rechts = Some("-".into());
    assert_eq!(zuruecksetzen(&mut p, false), 1);
    assert_eq!(p.bauteil_nach_id(k).unwrap().verweis, None);
    let l1 = zeile(&uebersicht(&p), VerweisArt::SchieneRechts, "L1", 1).clone();
    assert_eq!(l1.stand, Stand::Aus);
    assert_eq!(l1.auto, "2.A1");
    // Alle zurücksetzen
    assert_eq!(zuruecksetzen(&mut p, true), 1);
    assert_eq!(p.blaetter[0].schienen[0].verweis_rechts, None);
}

#[test]
fn taster_ohne_spule_fehlt_in_liste_und_csv() {
    let (mut p, [b1, _]) = projekt();
    p.bauteil_setzen(b1, "taster", "-S1", Lage::bei(Punkt::mm(150, 100)))
        .unwrap();
    let l = uebersicht(&p);
    assert!(l.iter().all(|q| q.name != "-S1"));
    let csv = als_csv(&l);
    assert!(csv.starts_with("\u{feff}Blatt;Ort;Art"));
    assert_eq!(csv.lines().count(), l.len() + 1);
}

#[test]
fn grundriss_und_stromlaufplan_zeigen_aufeinander() {
    let (mut p, [b1, b2]) = projekt();
    modul_haus::symbole_hinzufuegen(&mut p);
    let bei = |x, y| Lage::bei(Punkt::mm(x, y));
    for (blatt, symbol) in [(b1, "steckdose"), (b2, "steckdose_3polig")] {
        p.bauteil_setzen(blatt, symbol, "-X7", bei(250, 200))
            .unwrap();
    }
    // Schalter: Kontakt ohne Spule, der Verweis zeigt in den Grundriss
    for (blatt, symbol) in [(b1, "ausschalter"), (b2, "ausschalter_kontakt")] {
        p.bauteil_setzen(blatt, symbol, "-S7", bei(150, 200))
            .unwrap();
    }
    let l = uebersicht(&p);
    for name in ["-X7", "-S7"] {
        let oben = zeile(&l, VerweisArt::Grundriss, name, 1);
        let unten = zeile(&l, VerweisArt::Stromlaufplan, name, 2);
        assert_eq!((&oben.auto, &unten.auto), (&unten.ort, &oben.ort));
        assert_eq!(oben.stand, Stand::Auto);
    }
    // Am Schütz bleibt es beim Verweis zur Spule
    zeile(&l, VerweisArt::Kontakt, "-K1", 2);
    // Von Hand geht auch hier, "zurücksetzen" räumt auf
    p.blaetter[0].bauteile[2].verweis = Some("9.A1".into());
    assert_eq!(zuruecksetzen(&mut p, false), 1);
    assert_eq!(uebersicht(&p), l);
}
