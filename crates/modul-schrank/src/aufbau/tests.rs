use super::*;

fn beispiel() -> Projekt {
    let (mut p, _) = ecad_lib::beispiel::schalter_lampe();
    crate::beispiel_blatt(&mut p).unwrap();
    p
}

#[test]
fn geraete_aus_dem_plan_in_reihenfolge() {
    let p = beispiel();
    let g = geraete(&p);
    let namen: Vec<&str> = g.iter().map(|g| g.kennzeichen.as_str()).collect();
    // Einspeisung (Q) vorne, Klemmen hinten; Taster/Motor/Leuchten fehlen
    assert!(namen[0].starts_with("-Q"), "{namen:?}");
    assert!(namen.last().unwrap().starts_with("-X"), "{namen:?}");
    assert!(
        namen
            .iter()
            .all(|n| !n.starts_with("-S") && !n.starts_with("-M"))
    );
    // -Q2 (Spule + Hauptkontakte) nur einmal
    assert_eq!(namen.iter().filter(|n| **n == "-Q2").count(), 1);
    // Klemmen natürlich sortiert und einzeln
    let x: Vec<&&str> = namen.iter().filter(|n| n.starts_with("-X1:")).collect();
    assert_eq!(x.len(), 3, "{namen:?}");
    assert!(x[0].ends_with(":1"));
}

#[test]
fn standard_platte_aufteilung() {
    let p = standard_platte("P1", 600, 800);
    assert_eq!(p.schienen.len(), 3);
    assert_eq!(p.schienen[0].y, Laenge::mm(155));
    // Oben, 3 zwischen den Schienen, links, rechts
    assert_eq!(p.kanaele.len(), 6);
    // Schienen liegen nicht auf Kanälen
    for s in &p.schienen {
        assert!(
            p.kanaele
                .iter()
                .all(|k| !ueberlappen(s.rechteck_mm(), k.rechteck_mm()))
        );
    }
}

#[test]
fn automatisch_platzieren_ohne_befunde() {
    let mut p = beispiel();
    assert!(pruefen(&p).is_empty(), "ohne Platte keine Befunde");
    p.platten.push(standard_platte("P1", 600, 800));
    let alle = geraete(&p).len();
    assert_eq!(automatisch_platzieren(&mut p, 0), (alle, 0));
    // Zweites Mal: nichts mehr zu tun
    assert_eq!(automatisch_platzieren(&mut p, 0), (0, 0));
    assert!(pruefen(&p).is_empty(), "{:?}", pruefen(&p));
    // Klemmen auf der untersten Schiene
    let platte = &p.platten[0];
    let x = platte
        .geraete
        .iter()
        .find(|e| e.kennzeichen.starts_with("-X"))
        .unwrap();
    assert_eq!(platte.schiene_von(x), Some(2));
    let csv = als_csv(&p);
    assert!(csv.lines().nth(1).unwrap().starts_with("P1;-Q"), "{csv}");
    assert_eq!(csv.lines().count(), alle + 1);
}

#[test]
fn verschieben_rastet_und_pruefen_findet_fehler() {
    let mut p = beispiel();
    p.platten.push(standard_platte("P1", 600, 800));
    automatisch_platzieren(&mut p, 0);
    let erstes = p.platten[0].geraete[0].kennzeichen.clone();
    let zweites = p.platten[0].geraete[1].clone();
    // Fast auf Schiene 2 (y 365): rastet mittig ein
    verschieben(&mut p, 0, &erstes, 300.4, 330.0);
    let e = p.platten[0].einbau(&erstes).unwrap().clone();
    assert_eq!(e.position.x, Laenge::mm(300));
    assert_eq!(e.mitte_mm().1, 365.0);
    // Auf das zweite Gerät schieben: Überlappung
    let (x, y) = (zweites.position.x.als_mm(), zweites.position.y.als_mm());
    verschieben(&mut p, 0, &erstes, x + 5.0, y);
    let b = pruefen(&p);
    assert!(
        b.iter().any(|(w, t)| *w && t.contains("überlappt")),
        "{b:?}"
    );
    // Auf den Kanal oben und über den Rand
    verschieben(&mut p, 0, &erstes, -10.0, 30.0);
    let b = pruefen(&p);
    assert!(b.iter().any(|(_, t)| t.contains("Kabelkanal")), "{b:?}");
    assert!(b.iter().any(|(_, t)| t.contains("ragt über")), "{b:?}");
    assert!(
        b.iter()
            .any(|(w, t)| !*w && t.contains("keiner Hutschiene")),
        "{b:?}"
    );
    // Entfernen: dann "noch nicht eingebaut"
    assert!(entfernen(&mut p, 0, &erstes));
    let b = pruefen(&p);
    assert!(
        b.iter()
            .any(|(_, t)| t.contains("Noch nicht eingebaut") && t.contains(&erstes))
    );
}

#[test]
fn volle_schiene_und_fremdes_geraet() {
    let mut p = beispiel();
    // Kleine Platte: eine kurze Schiene
    p.platten.push(standard_platte("Klein", 300, 400));
    let (gesetzt, ohne) = automatisch_platzieren(&mut p, 0);
    assert!(ohne > 0 && gesetzt > 0, "{gesetzt} {ohne}");
    // Breites fremdes Gerät auf die Schiene (y = 155): Schiene zu voll
    p.platten[0].geraete.push(Einbau {
        kennzeichen: "-K99".into(),
        position: Punkt::mm(100, 115),
        breite: Laenge::mm(100),
        hoehe: Laenge::mm(80),
    });
    let b = pruefen(&p);
    assert!(b.iter().any(|(_, t)| t.contains("wenig Reserve")), "{b:?}");
    assert!(b.iter().any(|(w, t)| *w && t.contains("-K99")), "{b:?}");
}
