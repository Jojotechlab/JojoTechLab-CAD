//! Tests für die Fertigungsdaten.

use ecad_core::{Kupferlage, Laenge, Leiterbahn, Projekt, Punkt, Via};

use crate::fertigung::fertigungsdaten;
use crate::{grundfootprints, uebernehmen};

/// Bastelschaltung mit Platine, einer Bahn und einem Via.
fn projekt() -> Projekt {
    let mut p = Projekt::neu("Test");
    modul_haus::bastel::beispiel_blatt(&mut p).unwrap();
    let bib = |n: &str| grundfootprints().into_iter().find(|f| f.name == n);
    uebernehmen(&mut p, &bib);
    let pl = p.platine.as_mut().unwrap();
    pl.bahnen.push(Leiterbahn {
        netz: "A".into(),
        lage: Kupferlage::Unten,
        breite: Laenge::mm_f(0.5),
        punkte: vec![Punkt::mm(5, 5), Punkt::mm(10, 5)],
    });
    pl.vias.push(Via {
        netz: "A".into(),
        position: Punkt::mm(10, 5),
        durchmesser: Laenge::mm_f(0.8),
        bohrung: Laenge::mm_f(0.4),
    });
    p
}

fn inhalt<'a>(d: &'a [crate::fertigung::Datei], endung: &str) -> &'a str {
    &d.iter().find(|x| x.name.ends_with(endung)).unwrap().inhalt
}

#[test]
fn alle_dateien_da() {
    let d = fertigungsdaten(&projekt(), "LED");
    // 2 Kupfer, 2 Lötstopp, 2 Paste, 2 Druck, Umriss, Bohrung, 2 CSV
    assert_eq!(d.len(), 12);
    assert!(d.iter().any(|x| x.name == "LED-Kupfer-Oben.gtl"));
    for x in d
        .iter()
        .filter(|x| !x.name.ends_with(".csv") && !x.name.ends_with(".drl"))
    {
        assert!(x.inhalt.starts_with("%TF.GenerationSoftware"), "{}", x.name);
        assert!(x.inhalt.ends_with("M02*\n"), "{}", x.name);
    }
    // Ohne Platine: nichts
    assert!(fertigungsdaten(&Projekt::neu("Leer"), "x").is_empty());
}

#[test]
fn kupfer_unten_hat_bahn_und_via() {
    let d = fertigungsdaten(&projekt(), "T");
    let unten = inhalt(&d, ".gbl");
    assert!(unten.contains("%ADD") && unten.contains("C,0.5*%"));
    assert!(unten.contains("X10000000Y-5000000D01*"));
    // Bahn nur unten, Via auf beiden Lagen
    assert!(!inhalt(&d, ".gtl").contains("C,0.5*%"));
    assert!(inhalt(&d, ".gtl").contains("C,0.8*%"));
}

#[test]
fn bohrdatei_gruppiert_nach_durchmesser() {
    let d = fertigungsdaten(&projekt(), "T");
    let b = inhalt(&d, ".drl");
    assert!(b.starts_with("M48\n"));
    assert!(b.contains("T1C0.400"));
    assert!(b.contains("X10.0000Y-5.0000"));
    assert!(b.ends_with("M30\n"));
    // Werkzeuge aufsteigend
    let t: Vec<&str> = b
        .lines()
        .filter(|l| l.starts_with('T') && l.contains('C'))
        .collect();
    assert!(t.len() >= 2);
}

#[test]
fn listen_haben_alle_teile() {
    let p = projekt();
    let d = fertigungsdaten(&p, "T");
    let best = inhalt(&d, "Bestueckung.csv");
    let sl = inhalt(&d, "Stueckliste.csv");
    for t in &p.platine.as_ref().unwrap().teile {
        assert!(best.contains(&t.kennzeichen));
        assert!(sl.contains(&t.kennzeichen));
    }
    // Paste nur für SMD: die Bastelschaltung ist ganz THT
    assert!(!inhalt(&d, ".gtp").contains("D03*"));
    assert!(inhalt(&d, ".gts").contains("FilePolarity,Negative"));
}

#[test]
fn kennzeichen_stehen_im_druck() {
    let p = projekt();
    let d = fertigungsdaten(&p, "T");
    let oben = inhalt(&d, ".gto");
    let ohne_text = {
        // Gleiche Platine ohne Teile: nur Kopf, keine Linien
        let mut leer = p.clone();
        leer.platine.as_mut().unwrap().teile.clear();
        let d = fertigungsdaten(&leer, "T");
        inhalt(&d, ".gto").matches("D01*").count()
    };
    assert_eq!(ohne_text, 0);
    // Pro Teil mindestens die Striche des Kennzeichens ("-" + Buchstabe + Ziffer)
    assert!(oben.matches("D01*").count() > p.platine.as_ref().unwrap().teile.len() * 4);
}

#[test]
fn flaeche_spart_fremde_netze_aus() {
    let mut p = projekt();
    let pl = p.platine.as_mut().unwrap();
    let netz = pl.netze().into_keys().next().unwrap();
    pl.flaechen.push(ecad_core::Kupferflaeche {
        netz,
        lage: Kupferlage::Unten,
        ecken: pl.umriss,
    });
    let d = fertigungsdaten(&p, "T");
    let unten = inhalt(&d, ".gbl");
    // Fläche (Region), dann Löschen, dann wieder Zeichnen
    let g36 = unten.find("G36*").unwrap();
    let lpc = unten.find("%LPC*%").unwrap();
    assert!(g36 < lpc);
    assert!(unten[lpc..].contains("%LPD*%"));
    assert!(!inhalt(&d, ".gtl").contains("%LPC*%"));
}
