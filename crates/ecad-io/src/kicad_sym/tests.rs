// Tests für kicad_sym.rs (ausgelagert, unverändert).

use super::*;

/// Eigenes Test-Symbol im KiCad-Format (nicht aus der KiCad-Bibliothek kopiert).
const TEST: &str = r#"(kicad_symbol_lib (version 20251024)
  (symbol "Test_Widerstand"
    (property "Reference" "R" (at 2 0 90))
    (property "ki_keywords" "test")
    (symbol "Test_Widerstand_0_1"
      (rectangle (start -1 -2.54) (end 1 2.54) (stroke (width 0.25)))
    )
    (symbol "Test_Widerstand_1_1"
      (pin passive line (at 0 3.81 270) (length 1.27) (name "") (number "1"))
      (pin passive line (at 0 -3.81 90) (length 1.27) (name "") (number "2"))
    )
    (symbol "Test_Widerstand_2_1"
      (pin passive line (at 9 9 0) (length 1) (number "99"))
    )
  )
  (symbol "Test_Abgeleitet" (extends "Test_Widerstand"))
)"#;

#[test]
fn symbol_wird_umgerechnet() {
    let i = importieren(TEST, "Test", "KiCad: Test", KICAD_LIZENZ).unwrap();
    assert_eq!(i.symbole.len(), 1);
    let s = &i.symbole[0];
    assert_eq!(s.name, "Test:Test_Widerstand");
    assert_eq!(s.kennbuchstabe, "R");
    // Unit 2 wird nicht übernommen
    let nummern: Vec<&str> = s.pins.iter().map(|p| p.nummer.as_str()).collect();
    assert_eq!(nummern, ["1", "2"]);
    // Pin 1 oben in KiCad (y = +3,81) → bei uns oben (y negativ), auf dem Raster
    let raster = Laenge::mm_f(2.5);
    for p in &s.pins {
        assert_eq!(p.position.auf_raster(raster), p.position);
    }
    assert!(s.pins[0].position.y < s.pins[1].position.y);
    // 3,81 + 3,81 = 7,62 mm in KiCad → 7,5 mm bei uns
    assert_eq!(
        s.pins[1].position.y - s.pins[0].position.y,
        Laenge::mm_f(7.5)
    );
    // Rechteck + 2 Pin-Linien
    assert_eq!(s.grafik.len(), 3);
    assert_eq!(s.quelle.as_ref().unwrap().lizenz, KICAD_LIZENZ);
    assert!(i.hinweise.iter().any(|h| h.contains("abgeleitet")));
}

#[test]
fn bogen_geht_durch_die_mitte() {
    let pts = bogen((1.0, 0.0), (0.0, 1.0), (-1.0, 0.0));
    let mitte = pts[6];
    assert!((mitte.0 - 0.0).abs() < 1e-9 && (mitte.1 - 1.0).abs() < 1e-9);
    let andersrum = bogen((1.0, 0.0), (0.0, -1.0), (-1.0, 0.0));
    assert!((andersrum[6].1 + 1.0).abs() < 1e-9);
}

/// Eigenes Test-Symbol mit Bogen und gefüllten Formen.
const TEST_GEFUELLT: &str = r#"(kicad_symbol_lib (version 20251024)
  (symbol "Test_Diode"
    (pin_names (offset 0.5))
    (property "Reference" "D" (at 0 2 0))
    (symbol "Test_Diode_0_1"
      (polyline (pts (xy -1 1) (xy 1 0) (xy -1 -1) (xy -1 1)) (stroke (width 0.25)) (fill (type outline)))
      (circle (center 0 0) (radius 0.3) (stroke (width 0)) (fill (type outline)))
      (rectangle (start -2 -2) (end 2 2) (stroke (width 0.25)) (fill (type background)))
      (arc (start 2 0) (mid 0 2) (end -2 0) (stroke (width 0.25)))
    )
    (symbol "Test_Diode_1_1"
      (pin input line (at -3.81 0 0) (length 1.27) (name "A") (number "1"))
      (pin no_connect line (at 3.81 0 180) (length 1.27) (name "NC") (number "2"))
    )
  )
)"#;

#[test]
fn bogen_und_fuellung_werden_uebernommen() {
    let i = importieren(TEST_GEFUELLT, "Test", "KiCad: Test", KICAD_LIZENZ).unwrap();
    // Pin-Eigenschaften
    let pin = &i.symbole[0].pins[0];
    assert_eq!(
        (pin.art, pin.name.as_str(), pin.name_zeigen),
        (PinArt::Eingang, "A", true)
    );
    assert!(!pin.nummer_aus && !pin.darf_offen);
    assert!(i.symbole[0].pins[1].darf_offen, "NC bleibt frei");
    let g = &i.symbole[0].grafik;
    let zaehle = |f: fn(&Form) -> bool| g.iter().filter(|x| f(x)).count();
    assert_eq!(
        zaehle(|f| matches!(f, Form::Flaeche { .. })),
        1,
        "Dreieck gefüllt"
    );
    assert_eq!(
        zaehle(|f| matches!(f, Form::Scheibe { .. })),
        1,
        "Punkt gefüllt"
    );
    // "background" = nur Hintergrund, bleibt ein normales Rechteck
    assert_eq!(zaehle(|f| matches!(f, Form::Rechteck { .. })), 1);
    let bogen = g.iter().find(|f| matches!(f, Form::Bogen { .. })).unwrap();
    // KiCad y=+2 (oben) → bei uns y negativ: Bogen liegt oberhalb der Mitte
    let Form::Bogen { mitte, .. } = bogen else {
        unreachable!()
    };
    // Alle Punkte oberhalb der Mitte (kleines y), Höhe = Radius (2 × 2,5/2,54 mm)
    assert!(
        bogen
            .umriss()
            .iter()
            .all(|p| p.y <= mitte.y + Laenge(1_000))
    );
    let (min, _) = bogen.grenzen();
    assert!(((mitte.y - min.y).als_mm() - 2.0 * MASSSTAB).abs() < 0.01);
}

#[test]
fn falsche_datei() {
    assert_eq!(
        importieren("(kicad_pcb)", "x", "x", "x").unwrap_err(),
        ImportFehler::KeineBibliothek
    );
    assert!(importieren("(kicad_symbol_lib", "x", "x", "x").is_err());
    assert_eq!(kennbuchstabe("SW"), "S");
    assert_eq!(kennbuchstabe("K"), "K");
}

#[test]
fn mehrere_teile_geben_einen_hinweis() {
    let pin = |n: u32| {
        format!(r#"(pin input line (at 0 {n} 270) (length 2.54) (name "~") (number "{n}"))"#)
    };
    let text = format!(
        r#"(kicad_symbol_lib (symbol "Gatter" (property "Reference" "U" (at 0 0 0))
        (symbol "Gatter_1_1" {}) (symbol "Gatter_2_1" {})))"#,
        pin(1),
        pin(2)
    );
    let i = importieren(&text, "x", "x", "x").unwrap();
    assert_eq!(i.symbole[0].pins.len(), 1);
    assert!(
        i.hinweise.iter().any(|h| h.contains("2 Teile")),
        "{:?}",
        i.hinweise
    );
}
