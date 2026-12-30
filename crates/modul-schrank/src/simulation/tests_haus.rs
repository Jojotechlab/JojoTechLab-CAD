//! Haus-Schalter: Wechsel-, Kreuz- und Serienschaltung durchklicken.

use super::*;
use ecad_core::{Drehung, Lage, Punkt, SchienenSatz, alle_netzlisten};

/// (Symbol, Kennzeichen, Ort in mm, steht auf dem Kopf)
type Teil<'a> = (&'a str, &'a str, (i64, i64), bool);

/// Blatt mit L1, N, PE.
pub(super) fn plan(teile: &[Teil], leitungen: &[(&str, &str)]) -> Projekt {
    plan_mit(SchienenSatz::Wechselstrom, teile, leitungen)
}

/// Leitungen von "-S1:13" zu "-E1:X1" oder zu einer Schiene ("L1").
pub(super) fn plan_mit(satz: SchienenSatz, teile: &[Teil], leitungen: &[(&str, &str)]) -> Projekt {
    let mut p = Projekt::neu("T");
    crate::symbole_hinzufuegen(&mut p);
    modul_haus::symbole_hinzufuegen(&mut p);
    let b = p.blatt_anlegen("Stromlaufplan");
    p.schienen_satz_standard(b, satz).unwrap();
    for (symbol, name, (x, y), kopf) in teile {
        let mut lage = Lage::bei(Punkt::mm(*x, *y));
        if *kopf {
            lage.drehung = Drehung::Grad180;
        }
        p.bauteil_setzen(b, symbol, *name, lage).unwrap();
    }
    for (von, nach) in leitungen {
        let ort = |ziel: &str, p: &Projekt| -> Option<Punkt> {
            let (name, pin) = ziel.split_once(':')?;
            // Ein Relais hat mehrere Teile: das mit diesem Anschluss
            let mut teile = p.blaetter[0].bauteile.iter();
            teile.find_map(|t| p.pin_position(t, pin).filter(|_| t.kennzeichen == name))
        };
        let a = ort(von, &p).unwrap();
        // Ohne Doppelpunkt: senkrecht zur Schiene
        let e = ort(nach, &p).unwrap_or_else(|| {
            let mut s = p.blaetter[0].schienen.iter();
            Punkt::neu(a.x, s.find(|s| s.potenzial == *nach).unwrap().y)
        });
        p.leitung_ziehen(b, &[a, e]).unwrap();
    }
    p
}

pub(super) fn leuchtet(p: &Projekt, betaetigt: &[&str]) -> Vec<String> {
    let s = Schaltung::neu(p, &alle_netzlisten(p));
    for name in betaetigt {
        assert_eq!(s.bedienung(name), Some(Bedienung::Rastend), "{name}");
    }
    let mut z = Zustand {
        betaetigt: betaetigt.iter().map(|n| n.to_string()).collect(),
        ..Zustand::default()
    };
    let bild = s.rechnen(&mut z, 0.0);
    assert!(bild.warnungen.is_empty(), "{:?}", bild.warnungen);
    let teile = p.blaetter.iter().flat_map(|b| &b.bauteile);
    teile
        .filter(|t| bild.an.contains_key(&t.id))
        .map(|t| t.kennzeichen.clone())
        .collect()
}

#[test]
fn wechselschaltung_von_beiden_stellen() {
    let p = plan(
        &[
            ("wechselschalter_kontakt", "-S1", (40, 60), false),
            ("wechselschalter_kontakt", "-S2", (40, 80), true),
            ("leuchte_3polig", "-E1", (40, 100), false),
        ],
        &[
            ("-S1:L", "L1"),
            ("-S1:1", "-S2:2"),
            ("-S1:2", "-S2:1"),
            ("-S2:L", "-E1:L"),
            ("-E1:N", "N"),
            ("-E1:PE", "PE"),
        ],
    );
    assert!(leuchtet(&p, &[]).is_empty());
    assert_eq!(leuchtet(&p, &["-S1"]), ["-E1"]);
    assert_eq!(leuchtet(&p, &["-S2"]), ["-E1"]);
    assert!(leuchtet(&p, &["-S1", "-S2"]).is_empty());
}

#[test]
fn kreuzschaltung_von_drei_stellen() {
    let p = plan(
        &[
            ("wechselschalter_kontakt", "-S1", (40, 60), false),
            ("kreuzschalter_kontakt", "-S2", (40, 80), false),
            ("wechselschalter_kontakt", "-S3", (40, 100), true),
            ("leuchte_3polig", "-E1", (40, 120), false),
        ],
        &[
            ("-S1:L", "L1"),
            ("-S1:1", "-S2:1"),
            ("-S1:2", "-S2:2"),
            ("-S2:3", "-S3:2"),
            ("-S2:4", "-S3:1"),
            ("-S3:L", "-E1:L"),
            ("-E1:N", "N"),
        ],
    );
    let namen = ["-S1", "-S2", "-S3"];
    for stellung in 0..8 {
        let gedrueckt: Vec<&str> = (0..3)
            .filter(|i| stellung >> i & 1 == 1)
            .map(|i| namen[i])
            .collect();
        // Jeder Schalter ändert das Licht, egal wie die anderen stehen
        let an = gedrueckt.len() % 2 == 1;
        assert_eq!(!leuchtet(&p, &gedrueckt).is_empty(), an, "{gedrueckt:?}");
    }
}

#[test]
fn serienschalter_hat_zwei_wippen() {
    let p = plan(
        &[
            ("serienschalter_kontakt", "-S1", (40, 60), false),
            ("leuchte_3polig", "-E1", (30, 90), false),
            ("lampe", "-E2", (50, 90), false),
        ],
        &[
            ("-S1:L", "L1"),
            ("-S1:1", "-E1:L"),
            ("-S1:2", "-E2:X1"),
            ("-E1:N", "N"),
            ("-E2:X2", "N"),
        ],
    );
    assert_eq!(leuchtet(&p, &["-S1"]), ["-E1"]);
    assert_eq!(leuchtet(&p, &["-S1 (2)"]), ["-E2"]);
    assert_eq!(leuchtet(&p, &["-S1", "-S1 (2)"]), ["-E1", "-E2"]);
    // Linke Hälfte = erste Wippe, auch wenn das Symbol auf dem Kopf steht
    let mut t = p.blaetter[0].bauteile[0].clone();
    assert_eq!(geraet_bei(&t, Punkt::mm(38, 61)), "-S1");
    assert_eq!(geraet_bei(&t, Punkt::mm(42, 61)), "-S1 (2)");
    t.lage.drehung = Drehung::Grad180;
    assert_eq!(geraet_bei(&t, Punkt::mm(38, 61)), "-S1 (2)");
}

#[test]
fn grundriss_schaltet_und_leuchtet_mit() {
    let mut p = plan(
        &[
            ("sicherung", "-F1", (40, 50), false),
            ("ausschalter_kontakt", "-S1", (40, 70), false),
            ("leuchte_3polig", "-E1", (40, 90), false),
            ("steckdose_3polig", "-X1", (80, 90), false),
        ],
        &[
            ("-F1:1", "L1"),
            ("-F1:2", "-S1:L"),
            ("-S1:1", "-E1:L"),
            ("-E1:N", "N"),
            ("-X1:L", "L1"),
            ("-X1:N", "N"),
        ],
    );
    let g = p.blatt_anlegen("Grundriss");
    for (symbol, name, x) in [("ausschalter", "-S1", 30), ("leuchte", "-E1", 60)] {
        p.bauteil_setzen(g, symbol, name, Lage::bei(Punkt::mm(x, 60)))
            .unwrap();
    }
    // Die Steckdose hat immer Spannung, sie steht nur im Stromlaufplan
    assert_eq!(leuchtet(&p, &[]), ["-X1"]);
    assert_eq!(leuchtet(&p, &["-S1"]), ["-E1", "-X1", "-E1"]);
    let s = Schaltung::neu(&p, &alle_netzlisten(&p));
    let namen: Vec<&str> = s.bedienbar().into_keys().collect();
    assert_eq!(namen, ["-F1", "-S1"]);
}
