use super::*;

/// Beispielprojekt, Blatt 4 = Grundriss, Blatt 8 = Stromlaufplan dazu.
fn app() -> (ElektroCadApp, Id, Id) {
    let mut app = ElektroCadApp::neu();
    let (g, s) = (app.projekt.blaetter[3].id, app.projekt.blaetter[7].id);
    app.blatt_wechseln(g);
    (app, g, s)
}

fn setzen(app: &mut ElektroCadApp, symbol: &str, name: &str) -> Id {
    let lage = ecad_core::Lage::bei(Punkt::mm(200, 60));
    let p = &mut app.projekt;
    let id = p.bauteil_setzen(app.blatt, symbol, name, lage).unwrap();
    app.geaendert = true;
    app.auswahl = Some(Treffer::Bauteil(id));
    app.auswahl_geaendert();
    id
}

/// Teile mit diesem Kennzeichen je Blatt: [Grundriss, Stromlaufplan].
fn anzahl(app: &ElektroCadApp, name: &str) -> [usize; 2] {
    [3, 7].map(|b| {
        let teile = app.projekt.blaetter[b].bauteile.iter();
        teile.filter(|t| t.kennzeichen == name).count()
    })
}

#[test]
fn gegenstueck_haengt_an_der_maus() {
    let (mut app, g, s) = app();
    let x20 = setzen(&mut app, "steckdose_2fach", "-X20");
    app.gegenstueck_beginnen(x20);
    assert_eq!(app.blatt, s, "Blatt mit dem Stromlaufplan ist zu sehen");
    assert_eq!(app.symbol_wahl, "steckdose_3polig");
    assert_eq!(app.gegenstueck_wartet().map(|t| t.id), Some(x20));
    // Ein Teil aus der Datenbank gewählt: Das kommt dran, nicht das Gegenstück
    app.artikel_wahl = Some(("steckdose_3polig".into(), "X".into(), Default::default()));
    assert!(app.gegenstueck_wartet().is_none());
    app.artikel_wahl = None;
    app.gegenstueck_klick(x20, Punkt::mm(200, 100));
    assert_eq!(anzahl(&app, "-X20"), [1, 1]);
    assert_eq!(app.werkzeug, "Auswahl");
    assert!(app.gegenstueck_wartet().is_none());
    app.rueckgaengig(false);
    assert_eq!(anzahl(&app, "-X20"), [1, 0]);
    // Dose: eine Klemme nach der anderen, bis ein anderes Symbol dran ist
    app.blatt_wechseln(g);
    let dose = setzen(&mut app, "abzweigdose", "-X21");
    app.gegenstueck_beginnen(dose);
    app.gegenstueck_klick(dose, Punkt::mm(220, 100));
    app.gegenstueck_klick(dose, Punkt::mm(230, 100));
    assert_eq!(anzahl(&app, "-X21:2"), [0, 1]);
    app.symbol_waehlen("klemme");
    assert!(
        app.gegenstueck_wartet().is_none(),
        "neue Klemme, neue Leiste"
    );
}

#[test]
fn ohne_stromlaufplan_kommt_ein_neues_blatt() {
    let (mut app, _, s) = app();
    // Nur noch der Grundriss ist da
    app.projekt.blaetter.retain(|b| b.id != s);
    app.neu_berechnen();
    let e2 = app.projekt.bauteil("-E2").unwrap().id;
    let vorher = app.projekt.blaetter.len();
    app.gegenstueck_beginnen(e2);
    assert_eq!(app.projekt.blaetter.len(), vorher + 1);
    let neu = app.projekt.blaetter.last().unwrap();
    assert_eq!(
        (neu.id, neu.name.as_str()),
        (app.blatt, "Stromlaufplan Haus")
    );
    // Der Herd im Grundriss braucht L1, L2 und L3
    assert_eq!(neu.schienen.len(), 5);
    // Alle auf einmal: danach ist nichts mehr offen
    app.fehlende_einsetzen();
    app.neu_berechnen();
    let offen = |g: &&Geraet| g.stand == Stand::FehltImStromlaufplan;
    assert_eq!(app.verknuepfungen().iter().filter(offen).count(), 0);
}

#[test]
fn umbenennen_geht_in_beide_plaene_mit() {
    let (mut app, _, _) = app();
    let id = app.projekt.blaetter[3].bauteile.iter();
    let id = id.clone().find(|t| t.kennzeichen == "-X4").unwrap().id;
    app.auswahl = Some(Treffer::Bauteil(id));
    app.auswahl_geaendert();
    app.kennzeichen_text = "-X14".into();
    app.kennzeichen_uebernehmen(id);
    assert_eq!(anzahl(&app, "-X14"), [1, 1]);
    // Ohne Haken: nur hier, die Verknüpfung ist weg
    app.mehr.verknuepfung.nur_hier = true;
    app.kennzeichen_text = "-X15".into();
    app.kennzeichen_uebernehmen(id);
    assert_eq!(
        (anzahl(&app, "-X14"), anzahl(&app, "-X15")),
        ([0, 1], [1, 0])
    );
    // Neue Auswahl: Der Haken ist wieder da
    app.auswahl_geaendert();
    assert!(!app.mehr.verknuepfung.nur_hier);
}
