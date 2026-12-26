use super::*;
use ecad_core::{Punkt, Stromkreis};

fn bei(x: i64, y: i64) -> Lage {
    Lage::bei(Punkt::mm(x, y))
}

/// Blatt 1 = Grundriss mit Raum, Blatt 2 = Stromlaufplan.
fn plan() -> (Projekt, [Id; 2]) {
    let mut p = Projekt::neu("Haus");
    crate::symbole_hinzufuegen(&mut p);
    for s in ecad_lib::grundsymbole() {
        p.symbol_hinzufuegen(s).unwrap();
    }
    let g = p.blatt_anlegen("Grundriss");
    let s = p.blatt_anlegen("Stromlaufplan");
    p.raum_anlegen(g, "Küche", Punkt::mm(20, 20), Punkt::mm(100, 100))
        .unwrap();
    for k in ["F1", "F2"] {
        p.stromkreis_anlegen(Stromkreis::neu(k, "")).unwrap();
    }
    (p, [g, s])
}

fn zeile<'a>(liste: &'a [Geraet], name: &str) -> &'a Geraet {
    let mut treffer = liste.iter().filter(|g| g.kennzeichen == name);
    let g = treffer.next().unwrap_or_else(|| panic!("{name} fehlt"));
    assert!(treffer.next().is_none(), "{name} steht doppelt da");
    g
}

#[test]
fn uebersicht_zeigt_jeden_stand() {
    let (mut p, [g, s]) = plan();
    let x3 = p
        .bauteil_setzen(g, "steckdose", "-X3", bei(50, 50))
        .unwrap();
    p.stromkreis_zuordnen(x3, Some("F1")).unwrap();
    p.bauteil_setzen(g, "leuchte", "-E10", bei(150, 50))
        .unwrap();
    p.bauteil_setzen(g, "verteiler", "-UV1", bei(150, 90))
        .unwrap();
    p.bauteil_setzen(g, "abzweigdose", "-X2", bei(50, 90))
        .unwrap();
    p.bauteil_setzen(s, "steckdose_3polig", "-X3", bei(50, 50))
        .unwrap();
    p.bauteil_setzen(s, "taster", "-S9", bei(90, 50)).unwrap();
    let l = uebersicht(&p);
    let namen: Vec<&str> = l.iter().map(|g| g.kennzeichen.as_str()).collect();
    assert_eq!(namen, ["-E10", "-S9", "-UV1", "-X2", "-X3"]);
    let x3 = zeile(&l, "-X3");
    assert_eq!(x3.stand, Stand::Verknuepft);
    assert_eq!((x3.raum.as_str(), x3.stromkreis.as_str()), ("Küche", "F1"));
    assert!(x3.grundriss[0].ort.starts_with("1."));
    assert!(x3.stromlaufplan[0].ort.starts_with("2."));
    assert!(x3.hinweise.is_empty(), "{:?}", x3.hinweise);
    assert_eq!(zeile(&l, "-E10").stand, Stand::FehltImStromlaufplan);
    assert_eq!(zeile(&l, "-E10").raum, "");
    assert_eq!(zeile(&l, "-S9").stand, Stand::FehltImGrundriss);
    assert_eq!(zeile(&l, "-UV1").stand, Stand::NichtNoetig);
    assert_eq!(zeile(&l, "-X2").stand, Stand::NichtNoetig);
    let text = als_text(&p);
    assert!(text.contains("1 verknüpft, 1 fehlt im Stromlaufplan, 1 fehlt im Grundriss"));
    assert_eq!(als_csv(&p).lines().count(), 6);
}

#[test]
fn schaltschrank_stoert_nicht() {
    let (mut p, [g, s]) = plan();
    p.bauteil_setzen(g, "leuchte", "-E1", bei(50, 50)).unwrap();
    // Taster, Lampe und Klemmenleiste einer Steuerung: nichts davon gehört zum Haus
    for (symbol, name, x) in [
        ("taster", "-S1", 50),
        ("lampe", "-E9", 80),
        ("klemme", "-X1:1", 110),
    ] {
        p.bauteil_setzen(s, symbol, name, bei(x, 50)).unwrap();
    }
    assert_eq!(uebersicht(&p).len(), 1);
    assert!(pruefen(&p).is_empty());
    // Sobald ein Haus-Gerät auf dem Blatt steht, zählen Taster und Lampe mit
    p.bauteil_setzen(s, "leuchte_3polig", "-E1", bei(140, 50))
        .unwrap();
    let l = uebersicht(&p);
    let namen: Vec<&str> = l.iter().map(|g| g.kennzeichen.as_str()).collect();
    assert_eq!(namen, ["-E1", "-E9", "-S1"]);
}

#[test]
fn einsetzen_hin_und_zurueck() {
    let (mut p, [g, s]) = plan();
    let x3 = p
        .bauteil_setzen(g, "steckdose_2fach", "-X3", bei(50, 50))
        .unwrap();
    p.stromkreis_zuordnen(x3, Some("F2")).unwrap();
    let neu = einsetzen(&mut p, x3, s, bei(60, 60)).unwrap();
    let t = p.bauteil_nach_id(neu).unwrap();
    assert_eq!(
        (t.symbol.as_str(), t.kennzeichen.as_str()),
        ("steckdose_3polig", "-X3")
    );
    assert_eq!(t.stromkreis.as_deref(), Some("F2"));
    // Ein zweites Mal geht nicht
    assert!(einsetzen(&mut p, x3, s, bei(90, 60)).is_err());
    // Dose: Klemme für Klemme, zurück wieder die Dose
    let dose = p
        .bauteil_setzen(g, "abzweigdose", "-X7", bei(50, 90))
        .unwrap();
    for nummer in 1..=3 {
        let k = einsetzen(&mut p, dose, s, bei(20 + 10 * nummer, 90)).unwrap();
        let name = p.bauteil_nach_id(k).unwrap().kennzeichen.clone();
        assert_eq!(name, format!("-X7:{nummer}"));
    }
    let l = uebersicht(&p);
    assert_eq!(zeile(&l, "-X7").stand, Stand::Verknuepft);
    assert_eq!(zeile(&l, "-X7").stromlaufplan.len(), 3);
    p.bauteil_loeschen(dose).unwrap();
    let klemme = p.bauteil("-X7:2").unwrap().id;
    let neu = einsetzen(&mut p, klemme, g, bei(50, 90)).unwrap();
    assert_eq!(p.bauteil_nach_id(neu).unwrap().symbol, "abzweigdose");
    // Verteiler: kein Gegenstück
    let uv = p
        .bauteil_setzen(g, "verteiler", "-UV1", bei(80, 90))
        .unwrap();
    assert!(einsetzen(&mut p, uv, s, bei(150, 90)).is_err());
}

#[test]
fn hinweise_wenn_etwas_nicht_passt() {
    let (mut p, [g, s]) = plan();
    let a = p
        .bauteil_setzen(g, "wechselschalter", "-S1", bei(50, 50))
        .unwrap();
    let b = p
        .bauteil_setzen(s, "ausschalter_kontakt", "-S2", bei(50, 50))
        .unwrap();
    p.stromkreis_zuordnen(a, Some("F1")).unwrap();
    p.stromkreis_zuordnen(b, Some("F2")).unwrap();
    p.kennzeichen_aendern(b, "-S1").unwrap();
    let l = uebersicht(&p);
    let h = &zeile(&l, "-S1").hinweise;
    assert_eq!(h.len(), 2, "{h:?}");
    assert!(h[0].contains("Wechselschalter") && h[0].contains("Ausschalter"));
    assert!(h[1].contains("F1 im Grundriss, F2 im Stromlaufplan"));
    p.bauteil_setzen(g, "leuchte", "-E1", bei(80, 50)).unwrap();
    p.bauteil_setzen(s, "herd_5polig", "-E2", bei(80, 50))
        .unwrap();
    let befunde = pruefen(&p);
    let texte: Vec<&str> = befunde.iter().map(|(_, _, t)| t.as_str()).collect();
    assert_eq!(befunde.len(), 4, "{texte:?}");
    assert_eq!((befunde[0].0, befunde[0].1), (Some(2), true));
    assert_eq!(
        texte[2..],
        ["Fehlt im Stromlaufplan: -E1", "Fehlt im Grundriss: -E2"]
    );
}

#[test]
fn freie_partner_passen_zur_bauart() {
    let (mut p, [g, s]) = plan();
    for (symbol, name, x) in [
        ("steckdose", "-X1", 30),
        ("steckdose_2fach", "-X2", 50),
        ("leuchte", "-E1", 70),
        ("abzweigdose", "-X9", 90),
    ] {
        p.bauteil_setzen(g, symbol, name, bei(x, 50)).unwrap();
    }
    let partner = |p: &Projekt, id: Id| -> Vec<String> {
        let liste = uebersicht(p);
        let frei = freie_partner(p, &liste, p.bauteil_nach_id(id).unwrap());
        frei.into_iter().map(String::from).collect()
    };
    let x5 = p
        .bauteil_setzen(s, "steckdose_3polig", "-X5", bei(30, 50))
        .unwrap();
    assert_eq!(partner(&p, x5), ["-X1", "-X2"]);
    let lampe = p.bauteil_setzen(s, "lampe", "-E5", bei(60, 50)).unwrap();
    assert_eq!(partner(&p, lampe), ["-E1"]);
    // Verknüpfen = umbenennen, danach ist der Partner vergeben
    p.kennzeichen_aendern(x5, "-X2").unwrap();
    let x6 = p
        .bauteil_setzen(s, "steckdose_3polig", "-X6", bei(90, 50))
        .unwrap();
    assert_eq!(partner(&p, x6), ["-X1"]);
    // Vom Grundriss aus
    let e1 = p.bauteil("-E1").unwrap().id;
    assert_eq!(partner(&p, e1), ["-E5"]);
    // Unbekanntes Symbol: kein Vorschlag
    let k = p.bauteil_setzen(s, "spule", "-K1", bei(120, 50)).unwrap();
    assert!(partner(&p, k).is_empty());
}

#[test]
fn blatt_fuer_das_gegenstueck() {
    let (mut p, [g, s]) = plan();
    let ziel = |p: &Projekt, id: Id, jetzt: Id| {
        blatt_fuer(p, &uebersicht(p), p.bauteil_nach_id(id).unwrap(), jetzt)
    };
    let x1 = p
        .bauteil_setzen(g, "steckdose", "-X1", bei(50, 50))
        .unwrap();
    p.stromkreis_zuordnen(x1, Some("F1")).unwrap();
    // Noch kein Stromlaufplan. Ein leeres Blatt, das man gerade ansieht, geht
    assert_eq!(ziel(&p, x1, g), None);
    assert_eq!(ziel(&p, x1, s), Some(s));
    // F1 steht auf Blatt 2, F2 auf Blatt 3: jedes Teil zu seinem Stromkreis
    let s2 = p.blatt_anlegen("Stromlaufplan 2");
    for (blatt, name, kreis) in [(s, "-E1", "F1"), (s2, "-E2", "F2")] {
        let id = p
            .bauteil_setzen(blatt, "leuchte_3polig", name, bei(50, 50))
            .unwrap();
        p.stromkreis_zuordnen(id, Some(kreis)).unwrap();
    }
    assert_eq!(ziel(&p, x1, g), Some(s));
    p.stromkreis_zuordnen(x1, Some("F2")).unwrap();
    assert_eq!(ziel(&p, x1, g), Some(s2));
    p.stromkreis_zuordnen(x1, None).unwrap();
    assert_eq!(ziel(&p, x1, g), Some(s2), "ohne Stromkreis: das letzte");
    assert_eq!(ziel(&p, x1, s), Some(s), "gezeigtes Blatt passt schon");
    // Zurück: der Grundriss hat Räume
    let e1 = p.bauteil("-E1").unwrap().id;
    assert_eq!(ziel(&p, e1, s), Some(g));
}
