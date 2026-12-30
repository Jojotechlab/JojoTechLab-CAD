//! Wechsler, Sensor, FI, Umrichter, Klingel und Bewegungsmelder durchklicken.

use super::tests_haus::{leuchtet, plan, plan_mit};
use super::*;
use ecad_core::{Lage, Punkt, SchienenSatz, alle_netzlisten};

/// Kennzeichen der Verbraucher mit Spannung, wenn diese Schalter aus sind.
fn an_ohne(p: &Projekt, aus: &[&str]) -> Vec<String> {
    let s = Schaltung::neu(p, &alle_netzlisten(p));
    let mut z = Zustand::default();
    for name in aus {
        assert_eq!(s.bedienung(name), Some(Bedienung::Schalter), "{name}");
        z.aus.insert(name.to_string());
    }
    let bild = s.rechnen(&mut z, 0.0);
    assert!(bild.warnungen.is_empty(), "{:?}", bild.warnungen);
    let mut teile = p.blaetter.iter().flat_map(|b| &b.bauteile);
    let name = |id: &Id| teile.find(|t| t.id == *id).map(|t| t.kennzeichen.clone());
    bild.an.keys().filter_map(name).collect()
}

#[test]
fn motor_hinter_dem_umrichter() {
    let p = plan_mit(
        SchienenSatz::Drehstrom,
        &[
            ("ls_3polig", "-F1", (100, 60), false),
            ("frequenzumrichter", "-T1", (100, 90), false),
            ("motor", "-M1", (100, 130), false),
        ],
        &[
            ("-F1:1", "L1"),
            ("-F1:3", "L2"),
            ("-F1:5", "L3"),
            ("-F1:2", "-T1:L1"),
            ("-F1:4", "-T1:L2"),
            ("-F1:6", "-T1:L3"),
            ("-T1:U", "-M1:U1"),
            ("-T1:V", "-M1:V1"),
            ("-T1:W", "-M1:W1"),
            ("-T1:PE", "PE"),
            ("-M1:PE", "PE"),
        ],
    );
    assert_eq!(an_ohne(&p, &[]), ["-M1"]);
    assert!(an_ohne(&p, &["-F1"]).is_empty());
}

#[test]
fn fi_und_ls_schalten_alle_pole() {
    // (Symbol, Außenleiter oben/unten, N oben/unten)
    for (symbol, l, n) in [
        ("fi_2polig", ["1", "2"], ["3", "4"]),
        ("fi_4polig", ["5", "6"], ["7", "8"]),
        ("ls_2polig", ["1", "2"], ["3", "4"]),
        ("ls_4polig", ["3", "4"], ["7", "8"]),
    ] {
        let f = |pin: &str| format!("-F1:{pin}");
        let p = plan(
            &[
                (symbol, "-F1", (60, 60), false),
                ("leuchte_3polig", "-E1", (60, 90), false),
            ],
            &[
                (&f(l[0]), "L1"),
                (&f(l[1]), "-E1:L"),
                (&f(n[0]), "N"),
                (&f(n[1]), "-E1:N"),
            ],
        );
        assert_eq!(an_ohne(&p, &[]), ["-E1"], "{symbol}");
        assert!(an_ohne(&p, &["-F1"]).is_empty(), "{symbol}");
    }
}

/// Relais mit Wechsler: In Ruhe leuchtet die eine Lampe, angezogen die andere.
#[test]
fn wechsler_schaltet_mit_der_spule_um() {
    let p = plan(
        &[
            ("wahlschalter", "-S1", (40, 60), false),
            ("spule", "-K1", (40, 100), false),
            ("wechsler", "-K1", (80, 60), true),
            ("lampe", "-P1", (70, 100), false),
            ("lampe", "-P2", (100, 100), false),
        ],
        &[
            ("-S1:13", "L1"),
            ("-S1:14", "-K1:A1"),
            ("-K1:A2", "N"),
            ("-K1:11", "L1"),
            ("-K1:12", "-P1:X1"),
            ("-K1:14", "-P2:X1"),
            ("-P1:X2", "N"),
            ("-P2:X2", "N"),
        ],
    );
    assert!(p.pruefen().is_empty(), "{:?}", p.pruefen());
    assert_eq!(leuchtet(&p, &[]), ["-P1"]);
    assert_eq!(leuchtet(&p, &["-S1"]), ["-K1", "-P2"]);
}

#[test]
fn sensor_und_schluesselschalter_schalten_das_magnetventil() {
    let p = plan(
        &[
            ("schluesselschalter", "-S1", (60, 50), false),
            ("naeherungsschalter", "-B1", (60, 80), false),
            ("magnetventil", "-M1", (60, 110), false),
        ],
        &[
            ("-S1:13", "L1"),
            ("-S1:14", "-B1:1"),
            ("-B1:4", "-M1:A1"),
            ("-B1:3", "N"),
            ("-M1:A2", "N"),
        ],
    );
    assert!(leuchtet(&p, &["-B1"]).is_empty(), "Schlüssel fehlt");
    assert!(leuchtet(&p, &["-S1"]).is_empty(), "nichts erkannt");
    assert_eq!(leuchtet(&p, &["-S1", "-B1"]), ["-M1"]);
}

#[test]
fn bewegungsmelder_schaltet_licht_und_klingel() {
    let mut p = plan(
        &[
            ("bewegungsmelder_kontakt", "-B1", (60, 60), false),
            ("leuchte_3polig", "-E1", (60, 90), false),
            ("klingel_2polig", "-P1", (90, 90), false),
        ],
        &[
            ("-B1:L", "L1"),
            ("-B1:N", "N"),
            ("-B1:1", "-E1:L"),
            ("-B1:1", "-P1:1"),
            ("-E1:N", "N"),
            ("-P1:2", "N"),
        ],
    );
    assert!(leuchtet(&p, &[]).is_empty());
    assert_eq!(leuchtet(&p, &["-B1"]), ["-E1", "-P1"]);
    // Der Grundriss zeigt es mit
    let g = p.blatt_anlegen("Grundriss");
    let lage = ecad_core::Lage::bei(ecad_core::Punkt::mm(60, 60));
    p.bauteil_setzen(g, "klingel", "-P1", lage).unwrap();
    assert_eq!(leuchtet(&p, &["-B1"]), ["-E1", "-P1", "-P1"]);
}

#[test]
fn eigene_zeichnung_mit_weniger_anschluessen() {
    // Im Plan darf jeder das Symbol ändern: Dann fehlt etwas, aber nichts stürzt ab
    for anschluesse in 0..3 {
        let mut p = Projekt::neu("Eigene");
        crate::symbole_hinzufuegen(&mut p);
        modul_haus::symbole_hinzufuegen(&mut p);
        let symbole = p.symbole.values_mut();
        symbole.for_each(|s| s.pins.truncate(anschluesse));
        let b = p.blatt_anlegen("1");
        let namen: Vec<String> = p.symbole.keys().cloned().collect();
        for (i, name) in namen.iter().enumerate() {
            let lage = Lage::bei(Punkt::mm(20 * i as i64, 50));
            p.bauteil_setzen(b, name, format!("-K{i}"), lage).unwrap();
        }
        assert!(an_ohne(&p, &[]).is_empty());
    }
}
