//! Hersteller-Kataloge lesen: BMEcat (XML, mit ETIM oder ECLASS) und CSV.
//!
//! ```text
//!  Datei ─ (ZIP auspacken) ─ Zeichensatz → UTF-8 ─┬─ XML → bmecat.rs ─┐
//!                                                 └─ CSV → tabelle.rs ┴→ KatalogArtikel
//! ```
//!
//! Gelesen wird Stück für Stück: auch Dateien mit mehreren 100 MB brauchen
//! wenig Speicher. Preise werden bewusst nicht übernommen, sie veralten schnell.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ecad_core::Merkmal;

mod bmecat;
mod etim;
mod tabelle;
mod zeichen;

pub use tabelle::{Rolle, Zuordnung};

/// Längere Beschreibungen werden gekürzt.
const MAX_TEXT: usize = 2000;

/// Angaben zum Katalog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KatalogKopf {
    /// Name aus der Datei, sonst der Dateiname
    pub name: String,
    /// Firma, die den Katalog herausgibt ("" = steht nicht drin)
    pub lieferant: String,
    /// z. B. "BMEcat 2005" oder "CSV"
    pub format: String,
}

/// Ein Artikel aus einem Katalog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KatalogArtikel {
    pub nummer: String,
    pub hersteller: String,
    pub bezeichnung: String,
    pub beschreibung: String,
    pub ean: String,
    /// "EC000066" (ETIM) oder "ECLASS 27371003" ("" = keine)
    pub klasse: String,
    pub datenblatt: String,
    pub merkmale: Vec<Merkmal>,
    /// Nur aus CSV-Spalten, sonst leer
    pub kennbuchstabe: String,
    pub symbol: String,
    pub footprint: String,
}

/// Angaben vom Benutzer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Optionen {
    /// Hersteller für Artikel, bei denen keiner steht
    pub hersteller: String,
    /// CSV: welche Spalte ist was (`None` = an der Überschrift erkennen)
    pub spalten: Option<Zuordnung>,
}

/// Was beim Lesen gemeldet wird.
pub enum Ereignis {
    Kopf(KatalogKopf),
    /// Artikel und gelesener Anteil der Datei (0 bis 1)
    Artikel(Box<KatalogArtikel>, f32),
}

/// Erster Blick in die Datei.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Vorschau {
    pub kopf: KatalogKopf,
    /// CSV: Überschriften aller Spalten (leer bei XML)
    pub spalten: Vec<String>,
    /// CSV: benutzte Zuordnung
    pub zuordnung: Zuordnung,
    /// Die ersten Artikel
    pub beispiele: Vec<KatalogArtikel>,
}

/// Empfänger der Ereignisse: `Ok(false)` = aufhören zu lesen.
pub(crate) type Empfaenger<'a> = dyn FnMut(Ereignis) -> Result<bool, String> + 'a;

/// Katalog lesen und jeden Artikel an `f` geben.
/// `f` gibt `false` zurück, wenn es reicht.
pub fn lesen(
    pfad: &Path,
    optionen: &Optionen,
    f: &mut dyn FnMut(Ereignis) -> Result<bool, String>,
) -> Result<(), String> {
    datei_oeffnen(pfad, &mut |quelle, name| match quelle {
        Quelle::Xml(l, stand) => bmecat::lesen(l, name, optionen, &|| stand.anteil(), f),
        Quelle::Csv(l, stand) => {
            tabelle::Tabelle::oeffnen(l)?.lesen(name, optionen, &|| stand.anteil(), f)
        }
    })
}

/// Kopf, Spalten und die ersten `anzahl` Artikel ansehen, ohne etwas zu speichern.
pub fn vorschau(pfad: &Path, optionen: &Optionen, anzahl: usize) -> Result<Vorschau, String> {
    let mut v = Vorschau::default();
    datei_oeffnen(pfad, &mut |quelle, name| {
        let mut kopf = KatalogKopf::default();
        let mut beispiele = Vec::new();
        let mut merken = |e: Ereignis| {
            match e {
                Ereignis::Kopf(k) => kopf = k,
                Ereignis::Artikel(a, _) => beispiele.push(*a),
            }
            Ok(beispiele.len() < anzahl)
        };
        match quelle {
            Quelle::Xml(l, _) => bmecat::lesen(l, name, optionen, &|| 0.0, &mut merken)?,
            Quelle::Csv(l, _) => {
                let t = tabelle::Tabelle::oeffnen(l)?;
                v.spalten = t.spalten.clone();
                v.zuordnung = optionen
                    .spalten
                    .clone()
                    .unwrap_or_else(|| t.zuordnung.clone());
                merken(Ereignis::Kopf(tabelle::kopf(name)))?;
                // Ohne Artikelnummer-Spalte gibt es noch keine Beispiele:
                // der Benutzer wählt die Spalte erst aus
                if v.zuordnung.contains_key(&Rolle::Artikelnummer) {
                    t.lesen(name, optionen, &|| 0.0, &mut merken)?;
                }
            }
        }
        v.kopf = kopf;
        v.beispiele = beispiele;
        Ok(())
    })?;
    Ok(v)
}

// ---------- Datei öffnen ----------

/// Wie viel der Datei schon gelesen ist.
#[derive(Clone)]
struct Lesestand {
    gelesen: Arc<AtomicU64>,
    gesamt: u64,
}

impl Lesestand {
    fn anteil(&self) -> f32 {
        let g = self.gelesen.load(Ordering::Relaxed);
        (g as f32 / self.gesamt.max(1) as f32).min(1.0)
    }
}

/// Zählt die gelesenen Bytes für die Fortschritts-Anzeige.
struct Zaehler<R> {
    innen: R,
    gelesen: Arc<AtomicU64>,
}

impl<R: Read> Read for Zaehler<R> {
    fn read(&mut self, puffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.innen.read(puffer)?;
        self.gelesen.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// Lesbarer Inhalt, schon als UTF-8.
enum Quelle<'a> {
    Xml(&'a mut dyn BufRead, Lesestand),
    Csv(&'a mut dyn BufRead, Lesestand),
}

type Leser<'a> = dyn FnMut(Quelle<'_>, &str) -> Result<(), String> + 'a;

/// Datei öffnen, wenn nötig auspacken, und Art erkennen.
fn datei_oeffnen(pfad: &Path, f: &mut Leser<'_>) -> Result<(), String> {
    let fehler = |e: &dyn std::fmt::Display| format!("{}: {e}", pfad.display());
    let mut datei = File::open(pfad).map_err(|e| fehler(&e))?;
    let laenge = datei.metadata().map_err(|e| fehler(&e))?.len();
    let name = pfad
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut anfang = [0u8; 4];
    let n = datei.read(&mut anfang).map_err(|e| fehler(&e))?;
    datei.rewind().map_err(|e| fehler(&e))?;
    match &anfang[..n] {
        [] => Err("Die Datei ist leer".into()),
        [b'P', b'K', 3, 4] => {
            let mut archiv = zip::ZipArchive::new(BufReader::new(datei)).map_err(|e| fehler(&e))?;
            let i = groesster_katalog(&mut archiv)?;
            let innen = archiv.by_index(i).map_err(|e| fehler(&e))?;
            let laenge = innen.size();
            inhalt_oeffnen(innen, laenge, &name, f)
        }
        // Altes Excel-Format (.xls)
        [0xD0, 0xCF, 0x11, 0xE0] => Err(EXCEL.into()),
        [b'%', b'P', b'D', b'F'] => {
            Err("Das ist eine PDF-Datei. Gebraucht wird BMEcat (.xml), CSV oder ZIP.".into())
        }
        _ => inhalt_oeffnen(datei, laenge, &name, f),
    }
}

const EXCEL: &str = "Das ist eine Excel-Datei. Bitte in Excel oder LibreOffice öffnen und als CSV speichern (Speichern unter -> CSV).";

/// Im ZIP die größte XML-Datei suchen, sonst die größte CSV-Datei.
fn groesster_katalog<R: Read + Seek>(archiv: &mut zip::ZipArchive<R>) -> Result<usize, String> {
    let mut beste: Option<(bool, u64, usize)> = None;
    for i in 0..archiv.len() {
        let d = archiv.by_index_raw(i).map_err(|e| format!("ZIP: {e}"))?;
        let name = d.name().map_err(|e| format!("ZIP: {e}"))?.to_lowercase();
        if name == "xl/workbook.xml" {
            return Err(EXCEL.into());
        }
        if name.starts_with("__macosx") {
            continue;
        }
        let xml = name.ends_with(".xml");
        if xml || name.ends_with(".csv") || name.ends_with(".txt") {
            beste = beste.max(Some((xml, d.size(), i)));
        }
    }
    beste
        .map(|b| b.2)
        .ok_or_else(|| "Im ZIP ist keine XML- oder CSV-Datei".into())
}

/// Zeichensatz umwandeln und XML oder CSV erkennen.
fn inhalt_oeffnen(
    innen: impl Read,
    gesamt: u64,
    name: &str,
    f: &mut Leser<'_>,
) -> Result<(), String> {
    let stand = Lesestand {
        gelesen: Arc::default(),
        gesamt,
    };
    let zaehler = Zaehler {
        innen,
        gelesen: stand.gelesen.clone(),
    };
    let mut text = BufReader::new(zeichen::NachUtf8::neu(zaehler).map_err(|e| e.to_string())?);
    let anfang = text.fill_buf().map_err(|e| e.to_string())?;
    let xml = anfang
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|b| *b == b'<');
    if xml {
        f(Quelle::Xml(&mut text, stand), name)
    } else {
        f(Quelle::Csv(&mut text, stand), name)
    }
}

// ---------- Gemeinsames ----------

/// Text aufräumen: HTML-Marken weg, Leerraum zusammenfassen, Länge begrenzen.
fn sauber(text: &str) -> String {
    let mut ohne = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        let (vor, ab) = rest.split_at(i);
        ohne.push_str(vor);
        // "<br/>" ist eine Marke, "< 10 A" nicht
        let marke = ab[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        match ab.find('>') {
            Some(ende) if marke => {
                ohne.push(' ');
                rest = &ab[ende + 1..];
            }
            _ => {
                ohne.push('<');
                rest = &ab[1..];
            }
        }
    }
    ohne.push_str(rest);
    let kurz = ohne.split_whitespace().collect::<Vec<_>>().join(" ");
    kuerzen(&kurz, MAX_TEXT)
}

/// Auf höchstens `n` Zeichen kürzen.
fn kuerzen(text: &str, n: usize) -> String {
    match text.char_indices().nth(n) {
        Some((i, _)) => format!("{} …", text[..i].trim_end()),
        None => text.to_string(),
    }
}

/// Lücken füllen: Hersteller aus den Optionen, Bezeichnung aus dem Rest.
fn vervollstaendigen(a: &mut KatalogArtikel, hersteller: &str) {
    if a.hersteller.is_empty() {
        a.hersteller = hersteller.trim().to_string();
    }
    if a.bezeichnung.is_empty() {
        a.bezeichnung = if a.beschreibung.is_empty() {
            a.nummer.clone()
        } else {
            kuerzen(&a.beschreibung, 80)
        };
    }
}

#[cfg(test)]
mod tests;
