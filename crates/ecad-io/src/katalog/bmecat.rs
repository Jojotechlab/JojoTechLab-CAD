//! BMEcat lesen, Version 1.2 (`ARTICLE`) und 2005 (`PRODUCT`).
//!
//! Immer nur ein Artikel ist im Speicher, als kleiner Baum ([`Knoten`]).
//! Es wird nichts aus dem Internet nachgeladen (auch keine DTD).

use std::io::BufRead;

use ecad_core::Merkmal;
use quick_xml::events::{BytesStart, Event};

use super::{Empfaenger, Ereignis, KatalogArtikel, KatalogKopf, Optionen, etim, sauber};

/// So tief ist kein echter Katalog geschachtelt.
const MAX_TIEFE: usize = 64;

const UNVOLLSTAENDIG: &str = "Die Datei ist unvollständig (hört mittendrin auf)";

/// Ein XML-Element mit seinem Inhalt.
#[derive(Default)]
struct Knoten {
    name: String,
    sprache: String,
    /// Attribut `mode` (z. B. "delete")
    modus: String,
    text: String,
    kinder: Vec<Knoten>,
}

impl Knoten {
    fn neu(e: &BytesStart<'_>) -> Knoten {
        let mut k = Knoten {
            name: String::from_utf8_lossy(e.local_name().as_ref()).into_owned(),
            ..Knoten::default()
        };
        for a in e.attributes().flatten() {
            let wert = || String::from_utf8_lossy(&a.value).to_lowercase();
            match a.key.local_name().as_ref() {
                b"lang" => k.sprache = wert(),
                b"mode" => k.modus = wert(),
                _ => {}
            }
        }
        k
    }

    fn alle<'a>(&'a self, namen: &'a [&str]) -> impl Iterator<Item = &'a Knoten> {
        self.kinder
            .iter()
            .filter(|k| namen.contains(&k.name.as_str()))
    }

    fn kind(&self, namen: &[&str]) -> Option<&Knoten> {
        self.kinder
            .iter()
            .find(|k| namen.contains(&k.name.as_str()))
    }

    /// Text eines Kindes: Deutsch vor "ohne Sprache" vor anderen Sprachen.
    fn text(&self, namen: &[&str]) -> String {
        let rang = |k: &Knoten| match k.sprache.as_str() {
            "deu" | "ger" | "de" => 0,
            "" => 1,
            _ => 2,
        };
        self.kinder
            .iter()
            .filter(|k| namen.contains(&k.name.as_str()) && !k.text.trim().is_empty())
            .min_by_key(|k| rang(k))
            .map(|k| sauber(&k.text))
            .unwrap_or_default()
    }
}

/// Lese-Zustand mit Fehlermeldung samt Stelle in der Datei.
struct Xml<'a> {
    leser: quick_xml::Reader<&'a mut dyn BufRead>,
    puffer: Vec<u8>,
}

impl Xml<'_> {
    fn fehler(&self, e: impl std::fmt::Display) -> String {
        format!("XML-Fehler bei Byte {}: {e}", self.leser.buffer_position())
    }

    fn naechstes(&mut self) -> Result<Event<'static>, String> {
        self.puffer.clear();
        match self.leser.read_event_into(&mut self.puffer) {
            Ok(e) => Ok(e.into_owned()),
            // Syntax-Fehler heißt: eine Marke ist am Dateiende noch offen
            Err(quick_xml::Error::Syntax(_)) => Err(UNVOLLSTAENDIG.into()),
            Err(e) => Err(self.fehler(e)),
        }
    }

    /// Element mit allem Inhalt einlesen (Start-Marke ist schon gelesen).
    fn baum(&mut self, start: &BytesStart<'_>) -> Result<Knoten, String> {
        let mut stapel = vec![Knoten::neu(start)];
        loop {
            let ereignis = self.naechstes()?;
            let Some(oben) = stapel.last_mut() else {
                return Err(self.fehler("Aufbau passt nicht"));
            };
            match ereignis {
                Event::Start(e) => {
                    if stapel.len() >= MAX_TIEFE {
                        return Err(self.fehler("zu tief geschachtelt"));
                    }
                    stapel.push(Knoten::neu(&e));
                }
                Event::Empty(e) => oben.kinder.push(Knoten::neu(&e)),
                Event::Text(t) => oben.text.push_str(&String::from_utf8_lossy(&t)),
                Event::CData(t) => oben.text.push_str(&String::from_utf8_lossy(&t)),
                Event::GeneralRef(r) => match r.resolve_char_ref() {
                    Ok(Some(c)) => oben.text.push(c),
                    _ => oben.text.push_str(zeichen(&String::from_utf8_lossy(&r))),
                },
                Event::End(_) => {
                    if let Some(fertig) = stapel.pop() {
                        match stapel.last_mut() {
                            Some(eltern) => eltern.kinder.push(fertig),
                            None => return Ok(fertig),
                        }
                    }
                }
                Event::Eof => {
                    return Err(UNVOLLSTAENDIG.into());
                }
                _ => {}
            }
        }
    }
}

/// Benannte Zeichen wie `&amp;` und die Umlaute aus der BMEcat-1.2-DTD.
fn zeichen(name: &str) -> &'static str {
    match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "auml" => "ä",
        "ouml" => "ö",
        "uuml" => "ü",
        "Auml" => "Ä",
        "Ouml" => "Ö",
        "Uuml" => "Ü",
        "szlig" => "ß",
        "deg" => "°",
        "sup2" => "²",
        "sup3" => "³",
        "micro" => "µ",
        "plusmn" => "±",
        "Oslash" => "Ø",
        // Leerzeichen, auch für Unbekanntes: Wörter sollen nicht zusammenkleben
        _ => " ",
    }
}

pub(super) fn lesen(
    quelle: &mut dyn BufRead,
    dateiname: &str,
    optionen: &Optionen,
    anteil: &dyn Fn() -> f32,
    f: &mut Empfaenger<'_>,
) -> Result<(), String> {
    let mut xml = Xml {
        leser: quick_xml::Reader::from_reader(quelle),
        puffer: Vec::new(),
    };
    let mut kopf = KatalogKopf {
        name: dateiname.into(),
        ..KatalogKopf::default()
    };
    let (mut wurzel, mut kopf_gemeldet) = (false, false);
    loop {
        match xml.naechstes()? {
            Event::Start(e) => match e.local_name().as_ref() {
                b"BMECAT" => {
                    wurzel = true;
                    let version = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == b"version")
                        .map(|a| String::from_utf8_lossy(&a.value).into_owned())
                        .unwrap_or_default();
                    kopf.format = format!("BMEcat {version}").trim().to_string();
                }
                andere if !wurzel => {
                    return Err(format!(
                        "Das ist kein BMEcat-Katalog (die Datei beginnt mit <{}>)",
                        String::from_utf8_lossy(andere)
                    ));
                }
                b"HEADER" => kopf_lesen(&xml.baum(&e)?, &mut kopf),
                b"ARTICLE" | b"PRODUCT" => {
                    if !kopf_gemeldet {
                        kopf_gemeldet = true;
                        if !f(Ereignis::Kopf(kopf.clone()))? {
                            return Ok(());
                        }
                    }
                    let knoten = xml.baum(&e)?;
                    if let Some(mut a) = artikel(&knoten, &kopf.lieferant) {
                        super::vervollstaendigen(&mut a, &optionen.hersteller);
                        if !f(Ereignis::Artikel(Box::new(a), anteil()))? {
                            return Ok(());
                        }
                    }
                }
                _ => {}
            },
            Event::Eof if !wurzel => return Err("Das ist kein BMEcat-Katalog".into()),
            Event::Eof if !kopf_gemeldet => return Err("Im Katalog stehen keine Artikel".into()),
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

fn kopf_lesen(k: &Knoten, kopf: &mut KatalogKopf) {
    if let Some(l) = k.kind(&["SUPPLIER"]) {
        kopf.lieferant = l.text(&["SUPPLIER_NAME"]);
    }
    if let Some(katalog) = k.kind(&["CATALOG"]) {
        let name = katalog.text(&["CATALOG_NAME"]);
        let nummer = katalog.text(&["CATALOG_ID"]);
        if let Some(n) = [name, nummer].into_iter().find(|n| !n.is_empty()) {
            // Firma davor, sonst heißen viele Kataloge gleich ("Hauptkatalog")
            kopf.name = if kopf.lieferant.is_empty() || n.contains(&kopf.lieferant) {
                n
            } else {
                format!("{}: {n}", kopf.lieferant)
            };
        }
    }
}

/// Ein `ARTICLE`/`PRODUCT` auswerten. `None` = gelöschter Artikel oder nur Preise.
fn artikel(k: &Knoten, lieferant: &str) -> Option<KatalogArtikel> {
    if k.modus == "delete" {
        return None;
    }
    let d = k.kind(&["ARTICLE_DETAILS", "PRODUCT_DETAILS"])?;
    let mut a = KatalogArtikel {
        nummer: k.text(&["SUPPLIER_AID", "SUPPLIER_PID"]),
        hersteller: d.text(&["MANUFACTURER_NAME"]),
        bezeichnung: d.text(&["DESCRIPTION_SHORT"]),
        beschreibung: d.text(&["DESCRIPTION_LONG"]),
        ean: d.text(&["EAN", "INTERNATIONAL_PID"]),
        ..KatalogArtikel::default()
    };
    // Großhandels-Katalog: die Nummer des Herstellers zählt, nicht die des Händlers
    let beim_hersteller = d.text(&["MANUFACTURER_AID", "MANUFACTURER_PID"]);
    if a.hersteller.is_empty() {
        a.hersteller = lieferant.to_string();
    } else if !beim_hersteller.is_empty() {
        a.nummer = beim_hersteller;
    }
    if a.beschreibung == a.bezeichnung {
        a.beschreibung.clear();
    }
    let bloecke: Vec<&Knoten> = k.alle(&["ARTICLE_FEATURES", "PRODUCT_FEATURES"]).collect();
    a.klasse = klasse(&bloecke);
    for m in bloecke.iter().flat_map(|b| b.alle(&["FEATURE"])) {
        if let Some(m) = merkmal(m)
            && !a.merkmale.iter().any(|x| x.name == m.name)
        {
            a.merkmale.push(m);
        }
    }
    a.datenblatt = k.kind(&["MIME_INFO"]).map(datenblatt).unwrap_or_default();
    Some(a)
}

/// ETIM-Klasse, sonst ECLASS.
fn klasse(bloecke: &[&Knoten]) -> String {
    let mut eclass = String::new();
    for b in bloecke {
        let system = b.text(&["REFERENCE_FEATURE_SYSTEM_NAME"]).to_uppercase();
        let gruppe = b.text(&["REFERENCE_FEATURE_GROUP_ID"]);
        if system.contains("ETIM")
            && let Some(ec) = etim::klasse(&gruppe)
        {
            return ec;
        }
        if system.contains("CLASS") && !gruppe.is_empty() && eclass.is_empty() {
            eclass = format!("ECLASS {gruppe}");
        }
    }
    eclass
}

/// Ein technisches Merkmal. `None`, wenn nur unbekannte Nummern drinstehen.
fn merkmal(k: &Knoten) -> Option<Merkmal> {
    let mut name = k.text(&["FNAME"]);
    if name.is_empty() {
        name = k.text(&["FT_NAME"]);
    }
    let mut einheit = k.text(&["FUNIT"]);
    if etim::ist_nummer(&name, "EF") {
        let (n, e) = etim::merkmal(&name)?;
        (name, einheit) = (n.into(), e.into());
    } else if etim::ist_nummer(&einheit, "EU") {
        einheit.clear();
    }
    let mut werte: Vec<String> = Vec::new();
    for w in k.alle(&["FVALUE"]) {
        let w = sauber(&w.text);
        if !w.is_empty() && w != "-" && !etim::ist_nummer(&w, "EV") {
            werte.push(match w.as_str() {
                "true" => "ja".into(),
                "false" => "nein".into(),
                _ => w,
            });
        }
    }
    // Klartext zum Wert, wenn der Katalog einen mitliefert
    if werte.is_empty() {
        werte.extend(Some(k.text(&["FVALUE_DETAILS"])).filter(|t| !t.is_empty()));
    }
    (!name.is_empty() && !werte.is_empty()).then(|| Merkmal {
        name,
        // Zwei Werte sind ein Bereich, z. B. "0,75 … 2,5"
        wert: werte.join(" … "),
        einheit,
    })
}

/// Datenblatt aus den Anhängen heraussuchen.
fn datenblatt(info: &Knoten) -> String {
    let ist_datenblatt = |m: &&Knoten| {
        let zweck = m.text(&["MIME_PURPOSE"]).to_lowercase();
        let text = m.text(&["MIME_DESCR"]).to_lowercase();
        zweck == "data_sheet"
            || ["datenblatt", "datasheet", "data sheet"]
                .iter()
                .any(|w| text.contains(w))
    };
    let gefunden = info.alle(&["MIME"]).find(ist_datenblatt);
    gefunden
        .map(|m| m.text(&["MIME_SOURCE"]))
        .unwrap_or_default()
}
