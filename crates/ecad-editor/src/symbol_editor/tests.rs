// Tests für symbol_editor.rs (ausgelagert, unverändert).

use super::*;

/// Kleines Testsymbol: Linie, Rechteck, zwei Pins.
fn testsymbol() -> SymbolDef {
    let mut s = leer("t", "K");
    s.grafik.push(Form::linie_mm(&[(0.0, -5.0), (0.0, 5.0)]));
    s.grafik.push(Form::rechteck_mm((-2.5, -2.5), (5.0, 2.5)));
    pin_setzen(&mut s, Punkt::mm(0, -5), SYMBOL_RASTER);
    pin_setzen(&mut s, Punkt::mm(0, 5), SYMBOL_RASTER);
    s
}

#[test]
fn verschieben_haelt_pins_im_raster() {
    let mut s = testsymbol();
    // Nur Grafik: freie Verschiebung
    verschieben(
        &mut s,
        &[Element::Form(0)],
        Punkt::mm_f(1.0, 0.0),
        SYMBOL_RASTER,
    );
    assert_eq!(s.grafik[0], Form::linie_mm(&[(1.0, -5.0), (1.0, 5.0)]));
    // Mit Pin: auf 2,5 mm gerundet
    verschieben(
        &mut s,
        &[Element::Pin(0)],
        Punkt::mm_f(2.0, 0.4),
        SYMBOL_RASTER,
    );
    assert_eq!(s.pins[0].position, Punkt::mm_f(2.5, -5.0));
    assert!(pruefen(&s).is_empty());
}

#[test]
fn drehen_und_spiegeln_ganzes_symbol() {
    let mut s = testsymbol();
    let original = s.clone();
    drehen(&mut s, &[], SYMBOL_RASTER);
    // (0|-5) -> (-5|0): Pin wandert nach links
    assert_eq!(s.pins[0].position, Punkt::mm(-5, 0));
    // Rechteck bleibt links-oben / rechts-unten
    assert_eq!(s.grafik[1], Form::rechteck_mm((-2.5, -5.0), (2.5, 2.5)));
    for _ in 0..3 {
        drehen(&mut s, &[], SYMBOL_RASTER);
    }
    assert_eq!(s, original, "4 × 90° = wieder wie vorher");
    spiegeln(&mut s, &[], true, SYMBOL_RASTER);
    assert_eq!(s.grafik[1], Form::rechteck_mm((-5.0, -2.5), (2.5, 2.5)));
    spiegeln(&mut s, &[], true, SYMBOL_RASTER);
    spiegeln(&mut s, &[], false, SYMBOL_RASTER);
    assert_eq!(s.pins[0].position, Punkt::mm(0, 5));
    assert!(pruefen(&s).is_empty());
}

#[test]
fn auswahl_um_eigene_mitte_drehen() {
    let mut s = leer("t", "X");
    s.grafik.push(Form::linie_mm(&[(10.0, 0.0), (15.0, 0.0)]));
    drehen(&mut s, &[Element::Form(0)], SYMBOL_RASTER);
    // Mitte (12,5|0) bleibt stehen, Linie steht senkrecht
    assert_eq!(s.grafik[0], Form::linie_mm(&[(12.5, 2.5), (12.5, -2.5)]));
}

#[test]
fn bogen_spiegeln_und_gefuellt_anklicken() {
    let mut s = leer("t", "X");
    s.grafik
        .push(Form::bogen_mm((0.0, 0.0), (5.0, 0.0), (0.0, -5.0)));
    s.grafik
        .push(Form::flaeche_mm(&[(10.0, -2.5), (15.0, 0.0), (10.0, 2.5)]));
    let tol = Laenge::mm_f(0.5);
    // Auf dem Bogen (45°) und im Innern der Fläche
    assert_eq!(
        element_bei(&s, Punkt::mm_f(3.54, -3.54), tol),
        Some(Element::Form(0))
    );
    assert_eq!(
        element_bei(&s, Punkt::mm(11, 0), tol),
        Some(Element::Form(1))
    );
    // Ganzes Symbol links/rechts spiegeln: Bogen liegt dann links oben
    spiegeln(&mut s, &[], true, SYMBOL_RASTER);
    assert_eq!(s.grafik[0].grenzen(), (Punkt::mm(-5, -5), Punkt::mm(0, 0)));
    assert_eq!(s.grafik[0].umriss().first(), Some(&Punkt::mm(0, -5)));
    // Füllung aus: Fläche wird geschlossener Linienzug, Bogen bleibt
    let a = alle(&s);
    assert_eq!(fuellung_umschalten(&mut s, &a), 1);
    assert!(!s.grafik[1].ist_gefuellt());
}

#[test]
fn kopieren_einfuegen_und_rahmen() {
    let mut s = testsymbol();
    let alles = alle(&s);
    assert_eq!(alles.len(), 4);
    assert_eq!(
        rahmen(&s, &alles),
        Some((Punkt::mm_f(-2.5, -5.0), Punkt::mm(5, 5)))
    );
    let ablage = kopieren(&s, &[Element::Form(1), Element::Pin(1)]);
    let neu = einfuegen(&mut s, &ablage, Punkt::mm(10, 0), SYMBOL_RASTER);
    assert_eq!(neu, [Element::Form(2), Element::Pin(2)]);
    assert_eq!(s.pins[2].nummer, "3", "neue Pin-Nummer");
    assert_eq!(s.pins[2].position, Punkt::mm(10, 5));
    // Auswahl-Rahmen findet nur die Kopie
    let gefunden = im_rechteck(&s, Punkt::mm(6, -10), Punkt::mm(20, 10));
    assert_eq!(gefunden, [Element::Form(2), Element::Pin(2)]);
    elemente_loeschen(&mut s, &gefunden);
    assert_eq!(s, testsymbol());
}

#[test]
fn zeichnen_pins_pruefen() {
    let mut s = leer("mein_relais", "K");
    assert_eq!(pruefen(&s), ["Mindestens ein Anschluss (Pin) nötig"]);
    s.grafik.push(Form::rechteck_mm((-2.5, -2.5), (2.5, 2.5)));
    // Pin wird aufs Raster gezogen
    assert_eq!(
        pin_setzen(&mut s, Punkt::mm_f(0.4, -4.6), SYMBOL_RASTER),
        Some("1".into())
    );
    assert_eq!(s.pins[0].position, Punkt::mm(0, -5));
    assert_eq!(
        pin_setzen(&mut s, Punkt::mm(0, -5), SYMBOL_RASTER),
        None,
        "gleiche Stelle"
    );
    assert_eq!(
        pin_setzen(&mut s, Punkt::mm(0, 5), SYMBOL_RASTER),
        Some("2".into())
    );
    assert!(pruefen(&s).is_empty());
    // Doppelte Nummer wird erkannt
    s.pins[1].nummer = "1".into();
    assert_eq!(pruefen(&s), ["Pin-Nummer 1 gibt es doppelt"]);
    s.pins[1].nummer = "A2".into();
    assert_eq!(naechste_pinnummer(&s), "3");
}

#[test]
fn anklicken_und_loeschen() {
    let mut s = leer("x", "X");
    s.grafik.push(Form::linie_mm(&[(0.0, -5.0), (0.0, 5.0)]));
    s.grafik.push(Form::kreis_mm((10.0, 0.0), 2.5));
    pin_setzen(&mut s, Punkt::mm(0, 5), SYMBOL_RASTER);
    let tol = Laenge::mm_f(1.0);
    // Pin hat Vorrang vor der Linie am gleichen Ort
    assert_eq!(element_bei(&s, Punkt::mm(0, 5), tol), Some(Element::Pin(0)));
    assert_eq!(
        element_bei(&s, Punkt::mm(0, 0), tol),
        Some(Element::Form(0))
    );
    assert_eq!(
        element_bei(&s, Punkt::mm_f(12.5, 0.0), tol),
        Some(Element::Form(1))
    );
    assert_eq!(element_bei(&s, Punkt::mm(20, 20), tol), None);
    element_loeschen(&mut s, Element::Form(0));
    element_loeschen(&mut s, Element::Pin(0));
    assert_eq!(s.grafik.len(), 1);
    assert!(s.pins.is_empty());
}

#[test]
fn feines_pin_raster_mit_hinweis() {
    let fein = FEINSTES_RASTER;
    let mut s = leer("klein", "X");
    // 0,5-mm-Raster: Pin landet bei 0,5 statt 0
    assert_eq!(
        pin_setzen(&mut s, Punkt::mm_f(0.6, 0.0), fein),
        Some("1".into())
    );
    assert_eq!(s.pins[0].position, Punkt::mm_f(0.5, 0.0));
    assert!(pruefen(&s).is_empty(), "0,5 mm ist erlaubt");
    assert_eq!(hinweise(&s).len(), 1, "aber mit Hinweis");
    // Verschieben mit Pin hält das gewählte Raster
    verschieben(&mut s, &[Element::Pin(0)], Punkt::mm_f(0.4, 0.0), fein);
    assert_eq!(s.pins[0].position, Punkt::mm_f(1.0, 0.0));
    // Neben 0,5 mm ist ein Fehler
    s.pins[0].position = Punkt::mm_f(0.3, 0.0);
    assert_eq!(pruefen(&s), ["Pin 1 liegt nicht im 0,5-mm-Raster"]);
    // Im 2,5-mm-Raster: kein Hinweis
    s.pins[0].position = Punkt::mm(5, 0);
    assert!(hinweise(&s).is_empty());
}
