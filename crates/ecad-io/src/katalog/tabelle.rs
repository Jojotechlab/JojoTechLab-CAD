//! CSV-Tabellen lesen (aus Excel, Shops oder Hersteller-Listen).
//!
//! Trennzeichen und Überschriften werden erkannt. Spalten, die keine Rolle haben,
//! werden als technische Daten übernommen (außer Preise).

use std::collections::BTreeMap;
use std::io::{BufRead, Chain, Cursor, Read};

use ecad_core::Merkmal;

use super::{Empfaenger, Ereignis, KatalogArtikel, KatalogKopf, Optionen, etim, sauber};

/// So viel vom Anfang wird für die Erkennung angesehen.
const PROBE: u64 = 64 * 1024;
/// In so vielen Zeilen wird die Überschrift gesucht.
const KOPF_ZEILEN: usize = 20;

/// Bedeutung einer Spalte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rolle {
    Artikelnummer,
    Bezeichnung,
    Hersteller,
    Beschreibung,
    Ean,
    Klasse,
    Datenblatt,
    Kennbuchstabe,
    Symbol,
    Footprint,
}

/// Welche Spalte (ab 0) hat welche Rolle?
pub type Zuordnung = BTreeMap<Rolle, usize>;

impl Rolle {
    pub const ALLE: [Rolle; 10] = [
        Rolle::Artikelnummer,
        Rolle::Bezeichnung,
        Rolle::Hersteller,
        Rolle::Beschreibung,
        Rolle::Ean,
        Rolle::Klasse,
        Rolle::Datenblatt,
        Rolle::Kennbuchstabe,
        Rolle::Symbol,
        Rolle::Footprint,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Rolle::Artikelnummer => "Artikelnummer",
            Rolle::Bezeichnung => "Bezeichnung",
            Rolle::Hersteller => "Hersteller",
            Rolle::Beschreibung => "Beschreibung",
            Rolle::Ean => "EAN",
            Rolle::Klasse => "ETIM-Klasse",
            Rolle::Datenblatt => "Datenblatt",
            Rolle::Kennbuchstabe => "Kennbuchstabe",
            Rolle::Symbol => "Symbol",
            Rolle::Footprint => "Footprint",
        }
    }

    /// Übliche Überschriften, die beste zuerst (Schreibweise wie [`schluessel`]).
    fn ueberschriften(self) -> &'static [&'static str] {
        match self {
            Rolle::Artikelnummer => &[
                "herstellerartikelnummer",
                "herstellernummer",
                "manufacturerpartnumber",
                "mpn",
                "artikelnummer",
                "artikelnr",
                "artnr",
                "bestellnummer",
                "bestellnr",
                "mlfb",
                "typnummer",
                "teilenummer",
                "materialnummer",
                "partnumber",
                "partno",
                "ordernumber",
                "orderno",
                "articlenumber",
                "articleno",
                "itemnumber",
                "productid",
                "sku",
                "artikel",
            ],
            Rolle::Bezeichnung => &[
                "bezeichnung",
                "artikelbezeichnung",
                "kurztext",
                "kurzbeschreibung",
                "shortdescription",
                "produktname",
                "productname",
                "benennung",
                "designation",
                "beschreibung",
                "description",
                "titel",
                "name",
                "text",
            ],
            Rolle::Hersteller => &[
                "hersteller",
                "herstellername",
                "manufacturer",
                "manufacturername",
                "marke",
                "brand",
                "lieferant",
                "supplier",
            ],
            Rolle::Beschreibung => &[
                "langtext",
                "langbeschreibung",
                "longdescription",
                "beschreibung",
                "description",
                "details",
            ],
            Rolle::Ean => &["ean", "gtin", "eangtin", "gtinean", "eancode", "ean13"],
            Rolle::Klasse => &["etim", "etimklasse", "etimclass", "etimcode", "klasse"],
            Rolle::Datenblatt => &[
                "datenblatt",
                "datenblatturl",
                "datenblattlink",
                "datasheet",
                "datasheeturl",
                "url",
                "link",
            ],
            Rolle::Kennbuchstabe => &["kennbuchstabe", "kb"],
            Rolle::Symbol => &["symbol"],
            Rolle::Footprint => &["footprint"],
        }
    }
}

/// Überschrift vereinfachen: "Artikel-Nr." → "artikelnr".
fn schluessel(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Spalten an den Überschriften erkennen. Jede Spalte bekommt höchstens eine Rolle.
fn erkennen(kopf: &csv::StringRecord) -> Zuordnung {
    let namen: Vec<String> = kopf.iter().map(schluessel).collect();
    let mut z = Zuordnung::new();
    for rolle in Rolle::ALLE {
        let spalte = rolle.ueberschriften().iter().find_map(|u| {
            let i = namen.iter().position(|n| n == u)?;
            (!z.values().any(|belegt| *belegt == i)).then_some(i)
        });
        if let Some(i) = spalte {
            z.insert(rolle, i);
        }
    }
    z
}

fn csv_leser<R: Read>(quelle: R, trenner: u8) -> csv::Reader<R> {
    csv::ReaderBuilder::new()
        .delimiter(trenner)
        .has_headers(false)
        .flexible(true)
        .from_reader(quelle)
}

/// Eine Tabelle hat keine Angaben zum Katalog: der Dateiname ist der Name.
pub(super) fn kopf(dateiname: &str) -> KatalogKopf {
    KatalogKopf {
        name: dateiname.into(),
        lieferant: String::new(),
        format: "CSV".into(),
    }
}

/// Geöffnete Tabelle mit erkannter Überschrift.
pub(super) struct Tabelle<'a> {
    quelle: Chain<Cursor<Vec<u8>>, &'a mut dyn BufRead>,
    trenner: u8,
    /// Zeile mit den Überschriften (ab 0)
    kopf_zeile: usize,
    pub(super) spalten: Vec<String>,
    pub(super) zuordnung: Zuordnung,
}

impl<'a> Tabelle<'a> {
    pub(super) fn oeffnen(quelle: &'a mut dyn BufRead) -> Result<Tabelle<'a>, String> {
        let mut probe = Vec::new();
        (&mut *quelle)
            .take(PROBE)
            .read_to_end(&mut probe)
            .map_err(|e| e.to_string())?;
        // Trennzeichen und Zeile mit den meisten bekannten Überschriften
        let mut beste: Option<(usize, usize, u8, usize, csv::StringRecord)> = None;
        for trenner in *b";\t,|" {
            let mut leser = csv_leser(&probe[..], trenner);
            for (zeile, felder) in leser.records().take(KOPF_ZEILEN).enumerate() {
                // Letzte Zeile der Probe kann abgeschnitten sein: egal
                let Ok(felder) = felder else { break };
                let (treffer, breite) = (erkennen(&felder).len(), felder.len());
                if beste
                    .as_ref()
                    .is_none_or(|b| (treffer, breite) > (b.0, b.1))
                {
                    beste = Some((treffer, breite, trenner, zeile, felder));
                }
            }
        }
        let (_, breite, trenner, kopf_zeile, kopf) = beste.ok_or("Die Tabelle ist leer")?;
        if breite < 2 {
            return Err(
                "Keine Tabelle erkannt. Gebraucht wird BMEcat (.xml), CSV oder ein ZIP damit."
                    .into(),
            );
        }
        Ok(Tabelle {
            quelle: Cursor::new(probe).chain(quelle),
            trenner,
            kopf_zeile,
            spalten: kopf.iter().map(|s| s.trim().to_string()).collect(),
            zuordnung: erkennen(&kopf),
        })
    }

    pub(super) fn lesen(
        self,
        dateiname: &str,
        optionen: &Optionen,
        anteil: &dyn Fn() -> f32,
        f: &mut Empfaenger<'_>,
    ) -> Result<(), String> {
        let z = optionen.spalten.as_ref().unwrap_or(&self.zuordnung);
        if !z.contains_key(&Rolle::Artikelnummer) {
            return Err(format!(
                "Keine Spalte mit der Artikelnummer erkannt. Spalten in der Datei: {}",
                self.spalten.join(", ")
            ));
        }
        // Spalten ohne Rolle werden technische Daten
        let merkmale: Vec<(usize, &str)> = self
            .spalten
            .iter()
            .enumerate()
            .filter(|(i, name)| {
                let s = schluessel(name);
                let preis = ["preis", "price", "rabatt"].iter().any(|p| s.contains(p));
                !s.is_empty() && !preis && !z.values().any(|belegt| belegt == i)
            })
            .map(|(i, name)| (i, name.as_str()))
            .collect();
        if !f(Ereignis::Kopf(kopf(dateiname)))? {
            return Ok(());
        }
        let mut leser = csv_leser(self.quelle, self.trenner);
        for zeile in leser.records().skip(self.kopf_zeile + 1) {
            let zeile = zeile.map_err(|e| format!("CSV: {e}"))?;
            let feld = |r: Rolle| {
                z.get(&r)
                    .and_then(|i| zeile.get(*i))
                    .map(sauber)
                    .unwrap_or_default()
            };
            if zeile.iter().all(|s| s.trim().is_empty()) {
                continue; // Leerzeile
            }
            let klasse = feld(Rolle::Klasse);
            let mut a = KatalogArtikel {
                nummer: feld(Rolle::Artikelnummer),
                hersteller: feld(Rolle::Hersteller),
                bezeichnung: feld(Rolle::Bezeichnung),
                beschreibung: feld(Rolle::Beschreibung),
                ean: feld(Rolle::Ean),
                klasse: etim::klasse(&klasse).unwrap_or(klasse),
                datenblatt: feld(Rolle::Datenblatt),
                kennbuchstabe: feld(Rolle::Kennbuchstabe),
                symbol: feld(Rolle::Symbol),
                footprint: feld(Rolle::Footprint),
                merkmale: Vec::new(),
            };
            for (i, name) in &merkmale {
                let wert = zeile.get(*i).map(sauber).unwrap_or_default();
                if !wert.is_empty() {
                    a.merkmale.push(Merkmal {
                        name: name.to_string(),
                        wert,
                        einheit: String::new(),
                    });
                }
            }
            super::vervollstaendigen(&mut a, &optionen.hersteller);
            if !f(Ereignis::Artikel(Box::new(a), anteil()))? {
                return Ok(());
            }
        }
        Ok(())
    }
}
