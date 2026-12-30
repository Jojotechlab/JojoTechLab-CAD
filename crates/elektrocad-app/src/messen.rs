//! Messen, wie lange ein Bild im Fenster dauert (ohne Grafikkarte).
//!
//! cargo test --release -p elektrocad-app messen -- --ignored --nocapture

use std::time::Instant;

use super::*;
use ecad_core::Platine;

/// Mittlere Zeit in ms für `n` Durchläufe.
fn mittel(name: &str, n: u32, mut f: impl FnMut()) {
    let start = Instant::now();
    for _ in 0..n {
        f();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
    println!("{name:<34}{ms:>9.2} ms");
}

fn bild(app: &mut ElektroCadApp, ctx: &egui::Context) {
    let eingabe = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0))),
        events: vec![egui::Event::PointerMoved(Pos2::new(1000.0, 500.0))],
        ..Default::default()
    };
    let mut rahmen = eframe::Frame::_new_kittest();
    let aus = ctx.run(eingabe, |ctx| eframe::App::update(app, ctx, &mut rahmen));
    std::hint::black_box(ctx.tessellate(aus.shapes, aus.pixels_per_point));
}

#[test]
#[ignore = "nur zum Messen"]
fn messen_bild() {
    for (blaetter, pfade) in [(100, 38), (1, 1000)] {
        println!("{blaetter} Blätter mit je {pfade} Strompfaden");
        let mut app = ElektroCadApp::neu();
        app.projekt = ecad_lib::messplan::grosser_plan(blaetter, pfade);
        app.blatt = app.projekt.blaetter[blaetter / 2].id;
        app.neu_berechnen();
        let ctx = egui::Context::default();
        bild(&mut app, &ctx);
        mittel("Bild, nichts geändert", 20, || bild(&mut app, &ctx));
        let id = app.projekt.blatt(app.blatt).expect("Blatt").bauteile[1].id;
        let mut x = 20;
        mittel("Bild beim Ziehen eines Bauteils", 10, || {
            x += 5;
            app.bauteil_schieben(id, Punkt::mm(x, 145));
            bild(&mut app, &ctx);
        });
        mittel("nur neu berechnen", 10, || {
            app.geaendert = true;
            app.neu_berechnen();
        });
        app.bereich = Some(crate::seitenleiste::Bereich::Klemmen);
        bild(&mut app, &ctx);
        mittel("Bild mit offener Klemmenliste", 10, || bild(&mut app, &ctx));
        app.bereich = Some(crate::seitenleiste::Bereich::Projekt);
        let mut nr = 0;
        mittel("Blatt wechseln", 10, || {
            nr = (nr + 1) % blaetter;
            app.blatt_wechseln(app.projekt.blaetter[nr].id);
        });
    }
}

/// Platine mit `n` × `n` Teilen (je 8 Pads), Leiterbahnen zu den Nachbarn und Vias.
pub(crate) fn grosse_platine(n: i64) -> Platine {
    let pad = |nr: i64| ecad_core::Pad {
        nummer: (nr + 1).to_string(),
        position: Punkt::mm_f((nr % 4) as f64 * 2.54 - 3.81, (nr / 4) as f64 * 7.62 - 3.81),
        groesse: Punkt::mm_f(1.6, 1.6),
        form: ecad_core::PadForm::Rund,
        art: ecad_core::PadArt::Tht {
            bohrung: Laenge::mm_f(0.8),
        },
    };
    let fp = ecad_core::Footprint {
        name: "DIP8".into(),
        pads: (0..8).map(pad).collect(),
        courtyard: (Punkt::mm(-6, -6), Punkt::mm(6, 6)),
        ..Default::default()
    };
    let mut p = Platine {
        umriss: (Punkt::mm(0, 0), Punkt::mm(15 * n + 5, 15 * n + 5)),
        ..Default::default()
    };
    for i in 0..n * n {
        let (x, y) = (10 + 15 * (i % n), 10 + 15 * (i / n));
        // Pad 1 = Masse, Pad 8 = Versorgung, Pad 4 geht zum Nachbarn (Pad 2)
        let netze = [
            ("1", "GND".into()),
            ("8", "5V".into()),
            ("2", format!("S{i}")),
            ("4", format!("S{}", i + 1)),
            ("5", format!("T{}", i / 2)),
        ];
        p.teile.push(ecad_core::PlatinenTeil {
            kennzeichen: format!("-U{i}"),
            footprint: "DIP8".into(),
            lage: ecad_core::Lage::bei(Punkt::mm(x, y)),
            unten: false,
            netze: netze.into_iter().map(|(a, b)| (a.to_string(), b)).collect(),
        });
        if i % n + 1 < n && i % 3 != 0 {
            let start = Punkt::mm_f(x as f64 + 3.81, y as f64 - 3.81);
            let ziel = start + Punkt::mm_f(9.92, 0.0);
            p.bahnen.push(ecad_core::Leiterbahn {
                netz: format!("S{}", i + 1),
                lage: ecad_core::Kupferlage::Oben,
                breite: Laenge::mm_f(0.25),
                punkte: vec![start, ziel],
            });
            p.vias.push(ecad_core::Via {
                netz: format!("S{}", i + 1),
                position: ziel,
                durchmesser: Laenge::mm_f(0.8),
                bohrung: Laenge::mm_f(0.4),
            });
        }
    }
    p.footprints.insert("DIP8".into(), fp);
    p
}

#[test]
#[ignore = "nur zum Messen"]
fn messen_platine() {
    for n in [5, 15] {
        let platine = grosse_platine(n);
        println!(
            "Platine: {} Teile, {} Bahnen, {} Vias",
            platine.teile.len(),
            platine.bahnen.len(),
            platine.vias.len()
        );
        mittel("Luftlinien rechnen", 3, || {
            std::hint::black_box(modul_platine::luftlinien(&platine));
        });
        mittel("DRC prüfen", 3, || {
            std::hint::black_box(modul_platine::drc::pruefen(&platine));
        });
        let mut app = ElektroCadApp::neu();
        app.projekt.platine = Some(platine);
        app.platinen.offen = true;
        let ctx = egui::Context::default();
        bild(&mut app, &ctx);
        bild(&mut app, &ctx);
        mittel("Bild mit offener Platine", 5, || bild(&mut app, &ctx));
        let mut x = 0;
        mittel("Bild beim Ziehen auf der Platine", 5, || {
            x += 1;
            let p = app.projekt.platine.as_mut().expect("Platine");
            p.teile[7].lage.position.x = Laenge::mm(20 + x);
            bild(&mut app, &ctx);
        });
    }
}

#[test]
#[ignore = "nur zum Messen"]
fn messen_fenster() {
    let mut app = ElektroCadApp::neu();
    app.projekt = ecad_lib::messplan::grosser_plan(100, 38);
    app.blatt = app.projekt.blaetter[50].id;
    app.neu_berechnen();
    // Fenster einzeln öffnen (jeweils nur eins offen)
    type Schalten = fn(&mut ElektroCadApp, bool);
    let fenster: [(&str, Schalten); 7] = [
        ("Klemmenplan", |a, an| a.klemmenplan.offen = an),
        ("Kabel", |a, an| a.kabel.offen = an),
        ("Leitungen", |a, an| a.leitungen.offen = an),
        ("Stückliste", |a, an| a.stueck.offen = an),
        ("Betriebsmittel", |a, an| a.bmk.offen = an),
        ("Querverweise", |a, an| a.querverweis_fenster.offen = an),
        ("Schrank-Aufbau", |a, an| a.aufbau.offen = an),
    ];
    for (name, schalten) in fenster {
        let ctx = egui::Context::default();
        schalten(&mut app, true);
        bild(&mut app, &ctx);
        bild(&mut app, &ctx);
        mittel(&format!("Bild, Fenster {name}"), 3, || bild(&mut app, &ctx));
        schalten(&mut app, false);
    }
}

/// Grundriss mit 40 Geräten je Blatt, noch ohne Stromlaufplan.
fn grosses_haus(blaetter: i64) -> Projekt {
    let mut p = datei::leeres_projekt();
    p.blaetter.clear();
    for b in 0..blaetter {
        let blatt = p.blatt_anlegen(format!("Grundriss {}", b + 1));
        let kreis = format!("F{}", b + 1);
        p.stromkreis_anlegen(ecad_core::Stromkreis::neu(&kreis, ""))
            .expect("Stromkreis");
        for i in 0..40 {
            let (symbol, kb) =
                [("steckdose", "X"), ("leuchte", "E"), ("ausschalter", "S")][(i % 3) as usize];
            let lage = ecad_core::Lage::bei(Punkt::mm(30 + 15 * (i % 10), 40 + 25 * (i / 10)));
            let name = format!("-{kb}{}", b * 40 + i + 1);
            let id = p.bauteil_setzen(blatt, symbol, name, lage).expect("Teil");
            p.stromkreis_zuordnen(id, Some(&kreis)).expect("Kreis");
        }
    }
    p
}

#[test]
#[ignore = "nur zum Messen"]
fn messen_haus() {
    let mut app = ElektroCadApp::neu();
    app.projekt = grosses_haus(25);
    app.modul = Modul::Haus;
    mittel("1000 Geräte einsetzen", 1, || {
        modul_haus::entwurf::fehlende_einsetzen(&mut app.projekt).expect("Entwurf");
    });
    app.blatt = app.projekt.blaetter[12].id;
    let id = app.projekt.blaetter[12].bauteile[5].id;
    app.neu_berechnen();
    app.auswahl = Some(Treffer::Bauteil(id));
    app.auswahl_geaendert();
    let ctx = egui::Context::default();
    for offen in [false, true] {
        println!("Fenster „Grundriss und Stromlaufplan“ offen: {offen}");
        app.mehr.verknuepfung.offen = offen;
        bild(&mut app, &ctx);
        bild(&mut app, &ctx);
        mittel("Bild, nichts geändert", 10, || bild(&mut app, &ctx));
        let mut x = 20;
        mittel("Bild beim Ziehen eines Geräts", 10, || {
            x += 5;
            app.bauteil_schieben(id, Punkt::mm(x, 145));
            bild(&mut app, &ctx);
        });
    }
}

#[test]
#[ignore = "nur zum Messen"]
fn messen_ausgabe() {
    let plan = ecad_lib::messplan::grosser_plan(100, 38);
    mittel("PDF mit 100 Blättern", 3, || {
        std::hint::black_box(ecad_cli::pdf::pdf_daten(&plan));
    });
    let platine = grosse_platine(15);
    let mut projekt = ecad_core::Projekt::neu("Test");
    projekt.platine = Some(platine.clone());
    mittel("Gerber-Dateien", 3, || {
        std::hint::black_box(modul_platine::fertigung::fertigungsdaten(&projekt, "t"));
    });
    mittel("KiCad-Platine", 3, || {
        std::hint::black_box(modul_platine::kicad_pcb::kicad_pcb(&projekt, &platine));
    });
    mittel("STEP (3D)", 3, || {
        std::hint::black_box(modul_platine::platine_3d::platine_step(&platine, "t"));
    });
}

#[test]
#[ignore = "nur zum Messen"]
fn messen_suche() {
    use ecad_lib::datenbank::{Datenbank, Eintrag, Suche};
    let db = Datenbank::im_speicher().expect("Datenbank");
    mittel("100.000 Artikel einlesen", 1, || {
        let mut k = db
            .katalog_beginnen("Test", "csv", "t.csv")
            .expect("Katalog");
        for i in 0..100_000 {
            let e = Eintrag {
                bezeichnung: format!("Schütz {}-polig, Spule {} V", i % 5, i % 230),
                hersteller: format!("Firma {}", i % 20),
                artikelnummer: format!("AB-{i:06}"),
                beschreibung: "Leistungsschütz für Motoren, Hutschiene, Schraubklemmen".into(),
                ..Eintrag::default()
            };
            k.artikel(&e).expect("Artikel");
        }
        k.fertig().expect("Import");
    });
    for text in ["", "schütz 24 v", "ab-0500", "gibt es nicht"] {
        let suche = Suche {
            text: text.into(),
            grenze: 200,
            ..Suche::default()
        };
        mittel(&format!("Suche „{text}“"), 3, || {
            std::hint::black_box(db.suchen_mit(&suche).expect("Suche"));
        });
    }
    mittel("Hersteller-Liste", 3, || {
        std::hint::black_box(db.hersteller().expect("Liste"));
    });
}
