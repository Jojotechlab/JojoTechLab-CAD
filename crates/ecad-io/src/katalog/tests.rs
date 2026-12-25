//! Tests für das Lesen von Katalogen. Alle Artikel sind ausgedacht.

use std::io::Write;
use std::path::PathBuf;

use super::*;

/// Testdatei anlegen; wird am Ende gelöscht.
struct Datei(PathBuf);

impl Datei {
    fn neu(name: &str, inhalt: &[u8]) -> Datei {
        let ordner = std::env::temp_dir().join(format!("ecad-katalog-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let pfad = ordner.join(name);
        std::fs::write(&pfad, inhalt).unwrap();
        Datei(pfad)
    }

    fn lesen(&self, o: &Optionen) -> Result<(KatalogKopf, Vec<KatalogArtikel>), String> {
        let (mut kopf, mut liste) = (KatalogKopf::default(), Vec::new());
        lesen(&self.0, o, &mut |e| {
            match e {
                Ereignis::Kopf(k) => kopf = k,
                Ereignis::Artikel(a, anteil) => {
                    assert!((0.0..=1.0).contains(&anteil));
                    liste.push(*a);
                }
            }
            Ok(true)
        })?;
        Ok((kopf, liste))
    }

    fn gut(&self) -> (KatalogKopf, Vec<KatalogArtikel>) {
        self.lesen(&Optionen::default()).unwrap()
    }

    fn fehler(&self) -> String {
        self.lesen(&Optionen::default()).unwrap_err()
    }
}

impl Drop for Datei {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

const BMECAT_2005: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<BMECAT version="2005" xmlns="http://www.bmecat.org/bmecat/2005fd">
 <HEADER>
  <CATALOG><LANGUAGE default="true">deu</LANGUAGE><CATALOG_ID>K1</CATALOG_ID>
   <CATALOG_VERSION>1.0</CATALOG_VERSION><CATALOG_NAME>Hauptkatalog</CATALOG_NAME></CATALOG>
  <SUPPLIER><SUPPLIER_NAME>Muster AG</SUPPLIER_NAME></SUPPLIER>
 </HEADER>
 <T_NEW_CATALOG>
  <PRODUCT mode="new">
   <SUPPLIER_PID type="supplier_specific">LS-B16-1</SUPPLIER_PID>
   <PRODUCT_DETAILS>
    <DESCRIPTION_SHORT lang="eng">Circuit breaker</DESCRIPTION_SHORT>
    <DESCRIPTION_SHORT lang="deu">Leitungsschutzschalter B16 &amp; Zubeh&#246;r</DESCRIPTION_SHORT>
    <DESCRIPTION_LONG lang="deu"><![CDATA[Für Hutschiene<br/>Nennstrom < 20 A]]></DESCRIPTION_LONG>
    <INTERNATIONAL_PID type="ean">4000000000017</INTERNATIONAL_PID>
   </PRODUCT_DETAILS>
   <PRODUCT_FEATURES>
    <REFERENCE_FEATURE_SYSTEM_NAME>ECLASS-11.0</REFERENCE_FEATURE_SYSTEM_NAME>
    <REFERENCE_FEATURE_GROUP_ID>27141901</REFERENCE_FEATURE_GROUP_ID>
    <FEATURE><FNAME>Farbe</FNAME><FVALUE>grau</FVALUE></FEATURE>
   </PRODUCT_FEATURES>
   <PRODUCT_FEATURES>
    <REFERENCE_FEATURE_SYSTEM_NAME>ETIM-9.0</REFERENCE_FEATURE_SYSTEM_NAME>
    <REFERENCE_FEATURE_GROUP_ID>EC000042</REFERENCE_FEATURE_GROUP_ID>
    <FEATURE><FNAME>EF000227</FNAME><FVALUE>16</FVALUE><FUNIT>EU570001</FUNIT></FEATURE>
    <FEATURE><FNAME>EF008618</FNAME><FVALUE>1</FVALUE></FEATURE>
    <FEATURE><FNAME>EF007337</FNAME><FVALUE>1</FVALUE><FVALUE>25</FVALUE></FEATURE>
    <FEATURE><FNAME>EF000889</FNAME><FVALUE>EV000154</FVALUE></FEATURE>
    <FEATURE><FNAME>EF027113</FNAME><FVALUE>-</FVALUE></FEATURE>
   </PRODUCT_FEATURES>
   <PRODUCT_PRICE_DETAILS><PRODUCT_PRICE price_type="net_list"><PRICE_AMOUNT>9.99</PRICE_AMOUNT></PRODUCT_PRICE></PRODUCT_PRICE_DETAILS>
   <MIME_INFO>
    <MIME><MIME_TYPE>image/jpeg</MIME_TYPE><MIME_SOURCE>bild.jpg</MIME_SOURCE><MIME_PURPOSE>normal</MIME_PURPOSE></MIME>
    <MIME><MIME_TYPE>application/pdf</MIME_TYPE><MIME_SOURCE>https://example.com/ls.pdf</MIME_SOURCE><MIME_PURPOSE>data_sheet</MIME_PURPOSE></MIME>
   </MIME_INFO>
  </PRODUCT>
  <PRODUCT mode="delete"><SUPPLIER_PID>ALT</SUPPLIER_PID><PRODUCT_DETAILS><DESCRIPTION_SHORT>weg</DESCRIPTION_SHORT></PRODUCT_DETAILS></PRODUCT>
 </T_NEW_CATALOG>
</BMECAT>"#;

#[test]
fn bmecat_2005_mit_etim() {
    let (kopf, liste) = Datei::neu("a.xml", BMECAT_2005.as_bytes()).gut();
    assert_eq!(kopf.name, "Muster AG: Hauptkatalog");
    assert_eq!(kopf.format, "BMEcat 2005");
    assert_eq!(liste.len(), 1, "gelöschte Artikel zählen nicht");
    let a = &liste[0];
    assert_eq!(a.nummer, "LS-B16-1");
    assert_eq!(a.hersteller, "Muster AG", "Lieferant, wenn kein Hersteller");
    assert_eq!(a.bezeichnung, "Leitungsschutzschalter B16 & Zubehör");
    assert_eq!(a.beschreibung, "Für Hutschiene Nennstrom < 20 A");
    assert_eq!(a.ean, "4000000000017");
    assert_eq!(a.klasse, "EC000042", "ETIM geht vor ECLASS");
    assert_eq!(a.datenblatt, "https://example.com/ls.pdf");
    let m: Vec<String> = a
        .merkmale
        .iter()
        .map(|m| format!("{}={}", m.name, m.wert_text()))
        .collect();
    assert_eq!(
        m,
        [
            "Farbe=grau",
            "Bemessungsstrom=16 A",
            "Polzahl=1",
            "Querschnitt eindrähtig=1 … 25 mm²"
        ]
    );
}

#[test]
fn bmecat_12_latin1_vom_grosshandel() {
    let text = r#"<?xml version="1.0" encoding="ISO-8859-1"?>
<!DOCTYPE BMECAT SYSTEM "bmecat_new_catalog_1_2.dtd">
<BMECAT version="1.2"><HEADER><CATALOG><CATALOG_ID>G7</CATALOG_ID></CATALOG>
<SUPPLIER><SUPPLIER_NAME>Händler</SUPPLIER_NAME></SUPPLIER></HEADER><T_NEW_CATALOG>
<ARTICLE><SUPPLIER_AID>4711</SUPPLIER_AID><ARTICLE_DETAILS>
<DESCRIPTION_SHORT>Schütz f&uuml;r 24 V</DESCRIPTION_SHORT><EAN>123</EAN>
<MANUFACTURER_AID>SCH-1</MANUFACTURER_AID><MANUFACTURER_NAME>Muster AG</MANUFACTURER_NAME>
</ARTICLE_DETAILS><ARTICLE_FEATURES><FEATURE><FNAME>Spannung</FNAME><FVALUE>24</FVALUE><FUNIT>V</FUNIT></FEATURE></ARTICLE_FEATURES></ARTICLE>
</T_NEW_CATALOG></BMECAT>"#;
    let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(text);
    let (kopf, liste) = Datei::neu("b.xml", &bytes).gut();
    assert_eq!(kopf.name, "Händler: G7");
    let a = &liste[0];
    assert_eq!(a.bezeichnung, "Schütz für 24 V");
    // Nummer des Herstellers, nicht die des Händlers
    assert_eq!(
        (a.nummer.as_str(), a.hersteller.as_str()),
        ("SCH-1", "Muster AG")
    );
    assert_eq!(a.merkmale[0].wert_text(), "24 V");
}

#[test]
fn utf16_geht_auch() {
    let mut bytes = vec![0xFF, 0xFE];
    let text = BMECAT_2005.replace("UTF-8", "UTF-16");
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let (_, liste) = Datei::neu("u16.xml", &bytes).gut();
    assert_eq!(liste[0].bezeichnung, "Leitungsschutzschalter B16 & Zubehör");
}

#[test]
fn kaputte_dateien_geben_klare_fehler() {
    let halb = &BMECAT_2005[..BMECAT_2005.len() / 2];
    assert!(
        Datei::neu("h.xml", halb.as_bytes())
            .fehler()
            .contains("unvollständig")
    );
    let html = Datei::neu("w.xml", b"<html><body/></html>").fehler();
    assert!(html.contains("<html>"), "{html}");
    let leer = b"<BMECAT version=\"1.2\"><HEADER></HEADER></BMECAT>";
    assert!(Datei::neu("l.xml", leer).fehler().contains("keine Artikel"));
    assert!(Datei::neu("0.xml", b"").fehler().contains("leer"));
    let xls = Datei::neu("x.xls", &[0xD0, 0xCF, 0x11, 0xE0, 0]).fehler();
    assert!(xls.contains("als CSV speichern"), "{xls}");
    assert!(
        Datei::neu("t.txt", b"nur Text\nohne Tabelle")
            .fehler()
            .contains("Keine Tabelle")
    );
    let tief = format!("<BMECAT><ARTICLE>{}", "<A>".repeat(100_000));
    assert!(
        Datei::neu("tief.xml", tief.as_bytes())
            .fehler()
            .contains("tief")
    );
}

#[test]
fn csv_aus_excel() {
    // Windows-1252, Semikolon, Titelzeile davor, Zeilenumbruch in Anführungszeichen
    let text = "Preisliste 2027;;;;\r\n\
        Artikel-Nr.;Beschreibung;Hersteller;Listenpreis;Spannung\r\n\
        A-1;\"Schütz;\r\n3-polig\";Muster AG;12,50;24 V\r\n\
        ;;;;\r\n\
        A-2;Öffner;;1,00;\r\n";
    let (bytes, _, _) = encoding_rs::WINDOWS_1252.encode(text);
    let d = Datei::neu("liste.csv", &bytes);
    let o = Optionen {
        hersteller: "Ersatz GmbH".into(),
        spalten: None,
    };
    let (kopf, liste) = d.lesen(&o).unwrap();
    assert_eq!((kopf.name.as_str(), kopf.format.as_str()), ("liste", "CSV"));
    assert_eq!(liste.len(), 2);
    assert_eq!(liste[0].bezeichnung, "Schütz; 3-polig");
    assert_eq!(liste[0].hersteller, "Muster AG");
    assert_eq!(liste[1].hersteller, "Ersatz GmbH");
    // Preis wird nicht übernommen, Spannung schon
    assert_eq!(liste[0].merkmale.len(), 1);
    assert_eq!(liste[0].merkmale[0].name, "Spannung");
}

#[test]
fn csv_umlaut_erst_nach_der_probe() {
    // Zeichensatz zeigt sich erst weit hinten in der Datei
    let mut bytes = b"Artikelnummer,Bezeichnung\n".to_vec();
    for i in 0..20_000 {
        writeln!(bytes, "N{i},Klemme").unwrap();
    }
    bytes.extend_from_slice(b"X1,Sch\xFCtz\n");
    let (_, liste) = Datei::neu("spaet.csv", &bytes).gut();
    assert_eq!(liste.len(), 20_001);
    assert_eq!(liste[20_000].bezeichnung, "Schütz");
}

#[test]
fn utf8_zeichen_an_stueckgrenzen() {
    // Lauter 2-Byte-Zeichen: irgendwo liegt eine Stückgrenze mitten im Zeichen
    for versatz in ["", "x"] {
        let lang = format!("Artikelnummer;Bezeichnung\n{versatz}1;Ü\n") + &"2;ä\n".repeat(60_000);
        let (_, liste) = Datei::neu("grenze.csv", lang.as_bytes()).gut();
        assert_eq!(liste.len(), 60_001);
        assert!(liste[1..].iter().all(|a| a.bezeichnung == "ä"));
    }
}

#[test]
fn csv_spalten_von_hand() {
    let d = Datei::neu("hand.csv", b"Nr;Was;Farbe\n1;Lampe;rot\n");
    let v = vorschau(&d.0, &Optionen::default(), 3).unwrap();
    assert_eq!(v.spalten, ["Nr", "Was", "Farbe"]);
    assert!(v.beispiele.is_empty());
    assert!(d.fehler().contains("Nr, Was, Farbe"));
    let o = Optionen {
        spalten: Some([(Rolle::Artikelnummer, 0), (Rolle::Bezeichnung, 1)].into()),
        ..Optionen::default()
    };
    let v = vorschau(&d.0, &o, 3).unwrap();
    assert_eq!(v.beispiele[0].bezeichnung, "Lampe");
    assert_eq!(v.beispiele[0].merkmale[0].wert, "rot");
}

#[test]
fn vorschau_hoert_frueh_auf() {
    let mut text = String::from("Artikelnummer;Bezeichnung;Hersteller\n");
    (0..5000).for_each(|i| text.push_str(&format!("{i};Teil;M\n")));
    let d = Datei::neu("viele.csv", text.as_bytes());
    assert_eq!(
        vorschau(&d.0, &Optionen::default(), 3)
            .unwrap()
            .beispiele
            .len(),
        3
    );
}

#[test]
fn zip_nimmt_die_groesste_xml() {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (name, inhalt) in [
        ("klein.xml", "<x/>"),
        ("daten/katalog.xml", BMECAT_2005),
        ("lies.txt", &"viel Text ".repeat(1000)),
    ] {
        z.start_file(name, o).unwrap();
        z.write_all(inhalt.as_bytes()).unwrap();
    }
    let bytes = z.finish().unwrap().into_inner();
    assert_eq!(Datei::neu("k.zip", &bytes).gut().1.len(), 1);
}

#[test]
fn text_aufraeumen() {
    assert_eq!(sauber("a <b>fett</b>\n b"), "a fett b");
    assert_eq!(sauber("I < 10 A > 5"), "I < 10 A > 5");
    assert_eq!(sauber("offen <b"), "offen <b");
    assert_eq!(sauber(&"ä".repeat(5000)).chars().count(), MAX_TEXT + 2);
}
