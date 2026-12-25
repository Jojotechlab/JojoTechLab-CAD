//! Blattrahmen: Papierformat, Spalten (1, 2, …), Zeilen (A, B, …) und Schriftfeld.
//!
//! Aufbau wie üblich bei Stromlaufplänen (Orientierung: IEC 61082):
//! - oben eine Kopfzeile mit Spaltennummern
//! - links eine Randspalte mit Zeilenbuchstaben
//! - unten rechts das Schriftfeld
//!
//! Mit Spalte und Zeile bekommt jede Stelle eine Adresse, z. B. "B3".
//! Zusammen mit der Blattnummer entsteht ein Seitenverweis, z. B. "2.B3".

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::geometrie::{Laenge, Punkt};

/// Ein Rechteck von `min` (links oben) bis `max` (rechts unten).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rechteck {
    pub min: Punkt,
    pub max: Punkt,
}

impl Rechteck {
    /// Rechteck aus Millimeter-Werten (mit Komma möglich).
    pub fn mm(x0: f64, y0: f64, x1: f64, y1: f64) -> Rechteck {
        Rechteck {
            min: Punkt::neu(Laenge::mm_f(x0), Laenge::mm_f(y0)),
            max: Punkt::neu(Laenge::mm_f(x1), Laenge::mm_f(y1)),
        }
    }

    /// Liegt `p` im Rechteck (Rand eingeschlossen)?
    pub fn enthaelt(&self, p: Punkt) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    /// Überschneiden sich zwei Rechtecke mit echter Fläche?
    pub fn ueberlappt(&self, o: &Rechteck) -> bool {
        self.min.x < o.max.x && o.min.x < self.max.x && self.min.y < o.max.y && o.min.y < self.max.y
    }
}

/// Adresse einer Stelle auf dem Blatt: Zeile (Buchstabe) und Spalte (Zahl ab 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Feld {
    pub zeile: char,
    pub spalte: u32,
}

impl fmt::Display for Feld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.zeile, self.spalte)
    }
}

/// Seitenverweis im Format "Blatt.ZeileSpalte", z. B. "2.A1".
pub fn seitenverweis(blatt_nummer: usize, feld: Feld) -> String {
    format!("{blatt_nummer}.{feld}")
}

/// Papiergröße nach DIN EN ISO 216.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Papier {
    A4,
    #[default]
    A3,
    A2,
    A1,
    A0,
}

impl Papier {
    pub const ALLE: [Papier; 5] = [Papier::A4, Papier::A3, Papier::A2, Papier::A1, Papier::A0];

    /// (kurze Seite, lange Seite) in mm.
    pub fn masse_mm(self) -> (i64, i64) {
        match self {
            Papier::A4 => (210, 297),
            Papier::A3 => (297, 420),
            Papier::A2 => (420, 594),
            Papier::A1 => (594, 841),
            Papier::A0 => (841, 1189),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Papier::A4 => "A4",
            Papier::A3 => "A3",
            Papier::A2 => "A2",
            Papier::A1 => "A1",
            Papier::A0 => "A0",
        }
    }
}

/// Fehler beim Erstellen einer Blattvorlage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VorlageFehler {
    /// Spalten: 1 bis `MAX_SPALTEN`.
    SpaltenAnzahl(u32),
    /// Zeilen: 1 bis 26 (A–Z).
    ZeilenAnzahl(u32),
    /// Spalten oder Zeilen wären schmaler als `MIN_FELD`.
    FeldZuKlein,
    /// Das Schriftfeld (170 × 40 mm) passt nicht in den Zeichenbereich.
    SchriftfeldPasstNicht,
    /// Der Rahmen ragt über das Papier.
    RahmenPasstNicht,
}

impl fmt::Display for VorlageFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VorlageFehler::SpaltenAnzahl(n) => {
                write!(f, "{n} Spalten geht nicht (erlaubt: 1 bis {MAX_SPALTEN})")
            }
            VorlageFehler::ZeilenAnzahl(n) => {
                write!(f, "{n} Zeilen geht nicht (erlaubt: 1 bis 26, A–Z)")
            }
            VorlageFehler::FeldZuKlein => write!(f, "Spalten oder Zeilen wären kleiner als 10 mm"),
            VorlageFehler::SchriftfeldPasstNicht => {
                write!(f, "Das Schriftfeld passt nicht auf das Blatt")
            }
            VorlageFehler::RahmenPasstNicht => write!(f, "Der Rahmen ragt über das Papier"),
        }
    }
}

impl std::error::Error for VorlageFehler {}

/// Höchstens so viele Spalten.
pub const MAX_SPALTEN: u32 = 40;

/// Kleinste Spaltenbreite bzw. Zeilenhöhe.
pub(crate) const MIN_FELD_MM: f64 = 10.0;

/// Ränder um den Rahmen (mm): links, oben, rechts, unten; dazu die Randleiste.
const RAND_LINKS: f64 = 10.0;
const RAND_OBEN: f64 = 5.0;
const RAND_RECHTS: f64 = 12.5;
const RAND_UNTEN: f64 = 9.5;
const RANDLEISTE: f64 = 7.5;

/// Papierformat und Einteilung des Rahmens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blattformat {
    /// Papiergröße und Lage (für die Anzeige in der Vorlage)
    #[serde(default)]
    pub papier: Papier,
    #[serde(default = "ja")]
    pub quer: bool,
    /// Papier
    pub breite: Laenge,
    pub hoehe: Laenge,
    /// Zeichenbereich (ohne Kopfzeile und Randspalte)
    pub links: Laenge,
    pub oben: Laenge,
    pub spalten: u32,
    pub spalten_breite: Laenge,
    pub zeilen: u32,
    pub zeilen_hoehe: Laenge,
    /// Höhe der Kopfzeile = Breite der Randspalte
    pub randleiste: Laenge,
    /// Nummer der ersten Spalte (normal 1)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub spalte_start: u32,
    /// Buchstabe der ersten Zeile: 0 = A, 1 = B …
    #[serde(default, skip_serializing_if = "ist_null")]
    pub zeile_start: u32,
}

fn eins() -> u32 {
    1
}
fn ist_eins(n: &u32) -> bool {
    *n == 1
}
fn ist_null(n: &u32) -> bool {
    *n == 0
}

/// Standard beim LADEN alter Dateien ohne Blattformat: A3 quer (so wurden sie gezeichnet).
/// Neue Projekte bekommen `Blattformat::a4_quer()`.
impl Default for Blattformat {
    fn default() -> Self {
        Blattformat::a3_quer()
    }
}

fn ja() -> bool {
    true
}

/// Auf ein Vielfaches von 0,5 mm abrunden.
/// Früher 2,5 mm: bei A4 blieb dann bis zu 2 cm weißer Rand rechts/unten übrig.
/// A3 (12 × 10) bleibt genau gleich (32,5 × 27,5 mm).
fn feld_abrunden(mm: f64) -> f64 {
    (mm / 0.5).floor() * 0.5
}

impl Blattformat {
    /// A3 quer (420 × 297 mm), 12 Spalten × 10 Zeilen (A–J). Alle Maße im 2,5-mm-Raster.
    pub fn a3_quer() -> Blattformat {
        Blattformat::neu(Papier::A3, true, 12, 10).expect("A3 quer ist gültig")
    }

    /// A4 quer (297 × 210 mm), 8 Spalten × 6 Zeilen (A–F).
    /// Standard für NEUE Projekte (alte Dateien ohne Format bleiben A3, siehe `Default`).
    pub fn a4_quer() -> Blattformat {
        Blattformat::neu(Papier::A4, true, 8, 6).expect("A4 quer ist gültig")
    }

    /// Neue Vorlage. Spaltenbreite und Zeilenhöhe werden aus dem Papier berechnet
    /// und auf 0,5 mm abgerundet (kleiner Rest bleibt als Rand rechts bzw. unten).
    pub fn neu(
        papier: Papier,
        quer: bool,
        spalten: u32,
        zeilen: u32,
    ) -> Result<Blattformat, VorlageFehler> {
        if spalten == 0 || spalten > MAX_SPALTEN {
            return Err(VorlageFehler::SpaltenAnzahl(spalten));
        }
        if zeilen == 0 || zeilen > 26 {
            return Err(VorlageFehler::ZeilenAnzahl(zeilen));
        }
        let (kurz, lang) = papier.masse_mm();
        let (breite, hoehe) = if quer { (lang, kurz) } else { (kurz, lang) };
        let nutz_breite = breite as f64 - RAND_LINKS - RANDLEISTE - RAND_RECHTS;
        let nutz_hoehe = hoehe as f64 - RAND_OBEN - RANDLEISTE - RAND_UNTEN;
        let sb = feld_abrunden(nutz_breite / spalten as f64);
        let zh = feld_abrunden(nutz_hoehe / zeilen as f64);
        if sb < MIN_FELD_MM || zh < MIN_FELD_MM {
            return Err(VorlageFehler::FeldZuKlein);
        }
        let format = Blattformat {
            papier,
            quer,
            breite: Laenge::mm(breite),
            hoehe: Laenge::mm(hoehe),
            links: Laenge::mm_f(RAND_LINKS + RANDLEISTE),
            oben: Laenge::mm_f(RAND_OBEN + RANDLEISTE),
            spalten,
            spalten_breite: Laenge::mm_f(sb),
            zeilen,
            zeilen_hoehe: Laenge::mm_f(zh),
            randleiste: Laenge::mm_f(RANDLEISTE),
            spalte_start: 1,
            zeile_start: 0,
        };
        let z = format.zeichenbereich();
        if z.max.x - z.min.x < Laenge::mm(170) || z.max.y - z.min.y < Laenge::mm(40) {
            return Err(VorlageFehler::SchriftfeldPasstNicht);
        }
        Ok(format)
    }

    /// Papier als Rechteck.
    pub fn papier(&self) -> Rechteck {
        Rechteck {
            min: Punkt::default(),
            max: Punkt::neu(self.breite, self.hoehe),
        }
    }

    /// Zeichenbereich (innerhalb von Kopfzeile und Randspalte).
    pub fn zeichenbereich(&self) -> Rechteck {
        let min = Punkt::neu(self.links, self.oben);
        let max = Punkt::neu(
            Laenge(self.links.0 + self.spalten_breite.0 * self.spalten as i64),
            Laenge(self.oben.0 + self.zeilen_hoehe.0 * self.zeilen as i64),
        );
        Rechteck { min, max }
    }

    /// Äußerer Rahmen (Zeichenbereich + Kopfzeile + Randspalte).
    pub fn rahmen(&self) -> Rechteck {
        let z = self.zeichenbereich();
        Rechteck {
            min: Punkt::neu(z.min.x - self.randleiste, z.min.y - self.randleiste),
            max: z.max,
        }
    }

    /// Buchstabe der Zeile `i` (0 = A). Den Buchstaben I lassen wir NICHT aus,
    /// weil Jojos Vorlage A–J mit I verwendet.
    pub fn zeilen_buchstabe(i: u32) -> char {
        char::from(b'A' + (i % 26) as u8)
    }

    /// Beschriftung der Spalte `i` (ab 1), mit eigenem Start.
    pub fn spalten_nummer(&self, i: u32) -> u32 {
        i + self.spalte_start - 1
    }

    /// Beschriftung der Zeile `i` (ab 0), mit eigenem Start.
    pub fn zeilen_name(&self, i: u32) -> char {
        Self::zeilen_buchstabe(i + self.zeile_start)
    }

    /// Bereich der Spalte `nr` (ab 1).
    pub fn spalte(&self, nr: u32) -> Option<Rechteck> {
        if nr == 0 || nr > self.spalten {
            return None;
        }
        let z = self.zeichenbereich();
        let x0 = Laenge(self.links.0 + self.spalten_breite.0 * (nr as i64 - 1));
        Some(Rechteck {
            min: Punkt::neu(x0, z.min.y - self.randleiste),
            max: Punkt::neu(x0 + self.spalten_breite, z.max.y),
        })
    }

    /// Bereich der Zeile `i` (0 = A).
    pub fn zeile(&self, i: u32) -> Option<Rechteck> {
        if i >= self.zeilen {
            return None;
        }
        let z = self.zeichenbereich();
        let y0 = Laenge(self.oben.0 + self.zeilen_hoehe.0 * i as i64);
        Some(Rechteck {
            min: Punkt::neu(z.min.x - self.randleiste, y0),
            max: Punkt::neu(z.max.x, y0 + self.zeilen_hoehe),
        })
    }

    /// Feld (z. B. "B3") an einem Punkt. `None` außerhalb des Zeichenbereichs.
    /// Auf einer Grenzlinie zählt das Feld rechts bzw. unten.
    pub fn feld_bei(&self, p: Punkt) -> Option<Feld> {
        let z = self.zeichenbereich();
        if !z.enthaelt(p) {
            return None;
        }
        let spalte = ((p.x.0 - self.links.0) / self.spalten_breite.0).min(self.spalten as i64 - 1);
        let zeile = ((p.y.0 - self.oben.0) / self.zeilen_hoehe.0).min(self.zeilen as i64 - 1);
        Some(Feld {
            zeile: self.zeilen_name(zeile as u32),
            spalte: self.spalten_nummer(spalte as u32 + 1),
        })
    }
}

/// Eine fertige Blattvorlage zum Auswählen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vorlage {
    pub name: &'static str,
    pub papier: Papier,
    pub quer: bool,
    pub spalten: u32,
    pub zeilen: u32,
}

impl Vorlage {
    /// Vorlagen, die mit JojoTechLab CAD kommen.
    pub fn mitgeliefert() -> Vec<Vorlage> {
        let v = |name, papier, quer, spalten, zeilen| Vorlage {
            name,
            papier,
            quer,
            spalten,
            zeilen,
        };
        vec![
            v("Stromlaufplan A3 quer (12 × 10)", Papier::A3, true, 12, 10),
            v("Stromlaufplan A4 quer (8 × 6)", Papier::A4, true, 8, 6),
            v("Hausinstallation A4 hoch (6 × 8)", Papier::A4, false, 6, 8),
            v("Übersicht A2 quer (16 × 12)", Papier::A2, true, 16, 12),
        ]
    }

    /// Blattformat dieser Vorlage.
    pub fn format(&self) -> Result<Blattformat, VorlageFehler> {
        Blattformat::neu(self.papier, self.quer, self.spalten, self.zeilen)
    }
}

/// Inhalte des Schriftfelds (gelten für das ganze Projekt).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Schriftfeld {
    pub firma: String,
    pub titel: String,
    pub sachnummer: String,
    pub dokumentenart: String,
    pub erstellt_durch: String,
    pub ausgabedatum: String,
    pub abteilung: String,
    pub genehmigt_von: String,
    pub massstab: String,
}

/// Welcher Inhalt in einer Zelle des Schriftfelds steht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchriftfeldInhalt {
    Firma,
    Titel,
    Sachnummer,
    Dokumentenart,
    ErstelltDurch,
    Ausgabedatum,
    Abteilung,
    GenehmigtVon,
    Massstab,
    /// Blattnummer (wird automatisch eingesetzt)
    Blatt,
}

/// Eine Zelle im Schriftfeld: Lage, kleine Überschrift, Inhalt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchriftfeldZelle {
    pub bereich: Rechteck,
    pub ueberschrift: &'static str,
    pub inhalt: SchriftfeldInhalt,
}

impl Schriftfeld {
    /// Text für einen Inhalt, mit ersetzten {variablen} (siehe `variablen`).
    pub fn text(
        &self,
        inhalt: SchriftfeldInhalt,
        kontext: &crate::variablen::Kontext,
        eigene: &std::collections::BTreeMap<String, String>,
    ) -> String {
        crate::variablen::ersetzen(&self.roh_text(inhalt, kontext.blatt), kontext, eigene)
    }

    fn roh_text(&self, inhalt: SchriftfeldInhalt, blatt_nummer: usize) -> String {
        match inhalt {
            SchriftfeldInhalt::Firma => self.firma.clone(),
            SchriftfeldInhalt::Titel => self.titel.clone(),
            SchriftfeldInhalt::Sachnummer => self.sachnummer.clone(),
            SchriftfeldInhalt::Dokumentenart => self.dokumentenart.clone(),
            SchriftfeldInhalt::ErstelltDurch => self.erstellt_durch.clone(),
            SchriftfeldInhalt::Ausgabedatum => self.ausgabedatum.clone(),
            SchriftfeldInhalt::Abteilung => self.abteilung.clone(),
            SchriftfeldInhalt::GenehmigtVon => self.genehmigt_von.clone(),
            SchriftfeldInhalt::Massstab => self.massstab.clone(),
            SchriftfeldInhalt::Blatt => blatt_nummer.to_string(),
        }
    }

    /// Zellen des Schriftfelds, unten rechts im Zeichenbereich (170 × 40 mm).
    pub fn zellen(format: &Blattformat) -> Vec<SchriftfeldZelle> {
        let ende = format.zeichenbereich().max;
        let (x1, y1) = (ende.x.als_mm(), ende.y.als_mm());
        let x0 = x1 - 170.0;
        let y0 = y1 - 40.0;
        // Spalten: 57,5 | 57,5 | 55 mm; letzte Zeile rechts geteilt in Maßstab | Wert | Blatt
        let (a, b, c) = (x0 + 57.5, x0 + 115.0, x1 - 15.0);
        let zeile = |n: f64| y0 + 10.0 * n;
        use SchriftfeldInhalt as I;
        let z = |x0, y0, x1, y1, ueberschrift, inhalt| SchriftfeldZelle {
            bereich: Rechteck::mm(x0, y0, x1, y1),
            ueberschrift,
            inhalt,
        };
        vec![
            z(x0, zeile(0.0), a, zeile(3.0), "Firma", I::Firma),
            z(a, zeile(0.0), b, zeile(2.0), "Titel", I::Titel),
            z(b, zeile(0.0), x1, zeile(1.0), "Sachnummer", I::Sachnummer),
            z(
                b,
                zeile(1.0),
                x1,
                zeile(2.0),
                "Dokumentenart",
                I::Dokumentenart,
            ),
            z(
                a,
                zeile(2.0),
                b,
                zeile(3.0),
                "Erstellt durch",
                I::ErstelltDurch,
            ),
            z(
                b,
                zeile(2.0),
                x1,
                zeile(3.0),
                "Ausgabedatum",
                I::Ausgabedatum,
            ),
            z(x0, zeile(3.0), a, y1, "Abteilung", I::Abteilung),
            z(a, zeile(3.0), b, y1, "Genehmigt von", I::GenehmigtVon),
            z(b, zeile(3.0), c, y1, "Maßstab", I::Massstab),
            z(c, zeile(3.0), x1, y1, "Blatt", I::Blatt),
        ]
    }

    /// Bereich des ganzen Schriftfelds.
    pub fn bereich(format: &Blattformat) -> Rechteck {
        let ende = format.zeichenbereich().max;
        Rechteck {
            min: Punkt::neu(ende.x - Laenge::mm(170), ende.y - Laenge::mm(40)),
            max: ende,
        }
    }
}

#[cfg(test)]
mod tests;
