// Tests für den PDF-Schreiber.

use super::*;
use ecad_core::Projekt;
use ecad_core::blattbild::alle_blattbilder;

fn beispiel() -> Vec<u8> {
    let mut p = Projekt::neu("Test");
    p.schriftfeld.titel = "Schütz (Prüfung)".into();
    let b = p.blatt_anlegen("Blatt 1");
    p.schienen_satz_standard(b, ecad_core::SchienenSatz::Drehstrom)
        .unwrap();
    p.blatt_anlegen("Blatt 2");
    pdf_erzeugen(&alle_blattbilder(&p, "21.12.2026", &|_| false), "Test")
}

fn enthaelt(daten: &[u8], such: &[u8]) -> bool {
    daten.windows(such.len()).any(|w| w == such)
}

#[test]
fn pdf_hat_kopf_ende_und_zwei_a4_seiten() {
    let d = beispiel();
    assert!(d.starts_with(b"%PDF-1.4\n"));
    assert!(d.ends_with(b"%%EOF\n"));
    assert!(enthaelt(&d, b"/Count 2"));
    // A4 quer = 841,89 × 595,28 pt
    assert!(
        enthaelt(&d, b"/MediaBox [0 0 841.89 595.276]"),
        "MediaBox falsch"
    );
}

#[test]
fn xref_zeigt_auf_die_objekte() {
    let d = beispiel();
    // Lage der xref-Tabelle steht hinter "startxref"
    let ende = String::from_utf8_lossy(&d[d.len() - 40..]).to_string();
    let start: usize = ende
        .rsplit("startxref\n")
        .next()
        .and_then(|r| r.lines().next())
        .and_then(|z| z.parse().ok())
        .unwrap();
    // Ab dort ist alles ASCII
    let tabelle = std::str::from_utf8(&d[start..]).unwrap();
    assert!(tabelle.starts_with("xref\n0 "));
    // Jeder Eintrag zeigt auf "n 0 obj"
    let eintraege = tabelle.lines().skip(3).take_while(|z| z.ends_with(" n "));
    for (i, zeile) in eintraege.enumerate() {
        let lage: usize = zeile[..10].parse().unwrap();
        let soll = format!("{} 0 obj", i + 1);
        assert!(d[lage..].starts_with(soll.as_bytes()), "{zeile}");
    }
}

#[test]
fn umlaute_und_klammern_werden_maskiert() {
    assert_eq!(winansi("Schütz Ω"), b"Sch\xFCtz Ohm");
    assert_eq!(pdf_text("a(b)\\ä"), b"(a\\(b\\)\\\\\\344)".to_vec());
    let d = beispiel();
    assert!(enthaelt(&d, b"(Sch\\374tz \\(Pr\\374fung\\))"));
}

#[test]
fn textbreite_passt_zu_helvetica() {
    // "H" = 722/1000, bei 10 mm also 7,22 mm
    assert!((text_breite("H", 10.0) - 7.22).abs() < 1e-9);
    assert!((text_breite("ii", 1.0) - 0.444).abs() < 1e-9);
}

#[test]
fn zahlen_kurz() {
    assert_eq!(zahl(12.5), "12.5");
    assert_eq!(zahl(3.0), "3");
    assert_eq!(zahl(-0.0001), "0");
}

#[test]
fn logo_steht_einmal_in_der_datei_und_auf_jeder_seite() {
    use ecad_core::{Form, formblatt::FormElement};
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(20, 10, image::Rgba([0, 90, 200, 255]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let bild = crate::bild::aus_datei(png.get_ref()).unwrap();
    let mut p = Projekt::neu("Test");
    let b = p.blatt_anlegen("1");
    p.blatt_anlegen("2");
    let f = p.formblatt_mut(b).unwrap();
    let name = f.bild_aufnehmen("logo", bild);
    f.elemente.push(FormElement {
        bild: Some(name),
        ..FormElement::neu(Form::rechteck_mm((20.0, 20.0), (60.0, 60.0)))
    });
    let d = pdf_erzeugen(&alle_blattbilder(&p, "", &|_| false), "Test");
    let text = String::from_utf8_lossy(&d);
    assert_eq!(text.matches("/Subtype /Image").count(), 1);
    // Objekt 9: nach 2 Seiten. Platz 40 × 40, Bild 2:1 → 40 × 20, mittig
    assert_eq!(text.matches("/XObject << /B9 9 0 R >>").count(), 2);
    assert_eq!(text.matches("q 40 0 0 -20 20 50 cm /B9 Do Q").count(), 2);
    assert!(text.contains("/Size 10 "));
}
