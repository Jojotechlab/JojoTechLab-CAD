//! Blattbild: ein Blatt als einfache Liste von Linien, Kreisen und Texten (in mm).
//!
//! Ohne GUI. Wird für den PDF-Export benutzt (später auch SVG/Handy-Betrachter).
//! Inhalt wie am Bildschirm, aber ohne Raster, Auswahl und Warn-Markierungen.

mod bauteil_texte;
mod formblatt;
mod inhalt;
mod schienen;
#[cfg(test)]
mod tests;

pub use bauteil_texte::{Angaben, BauteilText, bauteil_texte};
pub use formblatt::{element, formblatt_elemente};
pub use schienen::{SchienenText, schienen_texte};

use crate::variablen::Kontext;
use crate::{Id, Projekt, Punkt, Rechteck, SchriftfeldInhalt, Verborgen};

/// Farbe als RGB.
pub type Rgb = (u8, u8, u8);

/// Normale Strichfarbe (fast schwarz, wie am Bildschirm).
pub const TINTE: Rgb = (20, 20, 20);
/// Grau für Nebentexte (Leitungsdaten, Raumnamen).
pub const GRAU: Rgb = (90, 90, 90);

/// Waagerechte Ausrichtung eines Texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waagerecht {
    Links,
    Mitte,
    Rechts,
}

/// Senkrechte Ausrichtung eines Texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Senkrecht {
    Oben,
    Mitte,
    Unten,
}

/// Ein Zeichenelement. Alle Maße in mm, y zeigt nach unten (wie im Blatt).
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    /// Linienzug. `geschlossen` = letzter Punkt zurück zum ersten.
    Linie {
        punkte: Vec<(f64, f64)>,
        breite: f64,
        farbe: Rgb,
        geschlossen: bool,
        fuellung: Option<Rgb>,
    },
    /// Kreis (Rand und/oder Füllung).
    Kreis {
        mitte: (f64, f64),
        radius: f64,
        breite: f64,
        farbe: Option<Rgb>,
        fuellung: Option<Rgb>,
    },
    /// Text. `hoehe` = Schriftgröße in mm (Abstand Unterlänge bis Oberlänge).
    Text {
        position: (f64, f64),
        text: String,
        hoehe: f64,
        farbe: Rgb,
        waagerecht: Waagerecht,
        senkrecht: Senkrecht,
    },
    /// Bild (Logo). `position` = Ecke links oben, `png` = Datei als Base64.
    Bild {
        position: (f64, f64),
        breite: f64,
        hoehe: f64,
        png: String,
    },
}

/// Ein ganzes Blatt zum Ausgeben.
#[derive(Debug, Clone, PartialEq)]
pub struct Blattbild {
    pub name: String,
    pub breite_mm: f64,
    pub hoehe_mm: f64,
    pub elemente: Vec<Element>,
}

/// Punkt in mm.
pub(crate) fn mm(p: Punkt) -> (f64, f64) {
    (p.x.als_mm(), p.y.als_mm())
}

/// Bild für ein Blatt. `datum` füllt {datum}.
/// `ohne_nummern(symbolname)` = true: keine Anschlussnummern (z. B. Haus-Symbole).
pub fn blattbild(
    projekt: &Projekt,
    blatt: Id,
    datum: &str,
    ohne_nummern: &dyn Fn(&str) -> bool,
) -> Option<Blattbild> {
    let geraete = crate::Geraete::neu(projekt);
    blattbild_mit(
        projekt,
        &geraete,
        blatt,
        datum,
        ohne_nummern,
        &Verborgen::default(),
    )
}

/// Wie [`blattbild`], die Geräte sind schon gesammelt (für viele Blätter).
fn blattbild_mit(
    projekt: &Projekt,
    geraete: &crate::Geraete,
    blatt: Id,
    datum: &str,
    ohne_nummern: &dyn Fn(&str) -> bool,
    verborgen: &Verborgen,
) -> Option<Blattbild> {
    let b = projekt.blatt(blatt)?;
    let format = projekt.format_von(blatt);
    let mut bild = Blattbild {
        name: b.name.clone(),
        breite_mm: format.breite.als_mm(),
        hoehe_mm: format.hoehe.als_mm(),
        elemente: Vec::new(),
    };
    let kontext = kontext(projekt, blatt, datum);
    let f = projekt.formblatt_oder_rahmen(blatt);
    bild.elemente = formblatt_elemente(&f, &kontext, &projekt.variablen);
    inhalt::inhalt(
        &mut bild.elemente,
        projekt,
        geraete,
        blatt,
        ohne_nummern,
        (&kontext, verborgen),
    );
    Some(bild)
}

/// Alle Blätter des Projekts in Reihenfolge.
pub fn alle_blattbilder(
    projekt: &Projekt,
    datum: &str,
    ohne_nummern: &(dyn Fn(&str) -> bool + Sync),
) -> Vec<Blattbild> {
    alle_blattbilder_mit(projekt, datum, ohne_nummern, &Verborgen::default())
}

/// Wie [`alle_blattbilder`], ohne die ausgeblendeten Ebenen.
pub fn alle_blattbilder_mit(
    projekt: &Projekt,
    datum: &str,
    ohne_nummern: &(dyn Fn(&str) -> bool + Sync),
    verborgen: &Verborgen,
) -> Vec<Blattbild> {
    let geraete = crate::Geraete::neu(projekt);
    let lohnt = projekt.blaetter.len() > 3;
    let bilder = crate::schnell::parallel(&projekt.blaetter, lohnt, |b| {
        blattbild_mit(projekt, &geraete, b.id, datum, ohne_nummern, verborgen)
    });
    bilder.into_iter().flatten().collect()
}

/// Werte für {blatt}, {datum} … (wie in der Oberfläche).
pub fn kontext(projekt: &Projekt, blatt: Id, datum: &str) -> Kontext {
    let sf = &projekt.schriftfeld;
    let mut k = Kontext {
        blatt: projekt.blatt_nummer(blatt).unwrap_or(1),
        blaetter: projekt.blaetter.len(),
        blattname: projekt
            .blatt(blatt)
            .map(|b| b.name.clone())
            .unwrap_or_default(),
        titel: sf.titel.clone(),
        projekt: projekt.name.clone(),
        massstab: sf.massstab.clone(),
        datum: datum.to_string(),
        ..Kontext::default()
    };
    // Auch im Schriftfeld dürfen Variablen stehen, z. B. Ausgabedatum = {datum}
    use SchriftfeldInhalt as I;
    let text = |i: I| sf.text(i, &k, &projekt.variablen);
    let (titel, massstab) = (text(I::Titel), text(I::Massstab));
    let felder = [
        I::Firma,
        I::Sachnummer,
        I::Dokumentenart,
        I::ErstelltDurch,
        I::Ausgabedatum,
        I::Abteilung,
        I::GenehmigtVon,
    ]
    .map(|i| (i.variable(), text(i)));
    k.titel = titel;
    k.massstab = massstab;
    k.schriftfeld = felder.into();
    k
}

/// Rechteck als geschlossener Linienzug.
pub(crate) fn rechteck(r: Rechteck, breite: f64, fuellung: Option<Rgb>) -> Element {
    rechteck_farbig(r, breite, TINTE, fuellung)
}

fn rechteck_farbig(r: Rechteck, breite: f64, farbe: Rgb, fuellung: Option<Rgb>) -> Element {
    let (a, b) = (mm(r.min), mm(r.max));
    Element::Linie {
        punkte: vec![a, (b.0, a.1), b, (a.0, b.1)],
        breite,
        farbe,
        geschlossen: true,
        fuellung,
    }
}

/// Text-Element (kurz). `hoehe` wie am Bildschirm (Texthöhe in mm);
/// die Schriftgröße ist 1,25 × so groß (so wirkt es gleich wie im Editor).
pub(crate) fn text(
    position: (f64, f64),
    text: &str,
    hoehe: f64,
    farbe: Rgb,
    waagerecht: Waagerecht,
    senkrecht: Senkrecht,
) -> Option<Element> {
    if text.is_empty() {
        return None;
    }
    Some(Element::Text {
        position,
        text: text.to_string(),
        hoehe: hoehe * 1.25,
        farbe,
        waagerecht,
        senkrecht,
    })
}
