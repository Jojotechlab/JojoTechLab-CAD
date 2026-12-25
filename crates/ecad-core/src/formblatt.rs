//! Formblatt: frei gezeichnete Ebene unter dem Plan (Rahmen, Schriftfeld, Logo).
//!
//! Ohne eigenes Formblatt gilt der automatische Rahmen: `erzeugen` baut ihn aus
//! Spalten und Zeilen. Dieselbe Zeichnung ist der Start zum Selbermachen.
//! Texte dürfen {variablen} enthalten, z. B. "Blatt {blatt} von {blaetter}".

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rahmen::{MIN_FELD_MM, SchriftfeldInhalt, VorlageFehler};
use crate::{Blattformat, Form, Laenge, Punkt, Rechteck, Schriftfeld};

/// Farbe als RGB.
type Rgb = (u8, u8, u8);

const DICK: Laenge = Laenge(500_000);
const DUENN: Laenge = Laenge(250_000);
/// Schwarz wie im Plan.
const TINTE: Rgb = (20, 20, 20);
/// Papierfarbe im Schriftfeld.
const PAPIER: Rgb = (252, 252, 250);

/// Waagerechte Ausrichtung eines Texts (senkrecht immer Mitte).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ausrichtung {
    Links,
    #[default]
    Mitte,
    Rechts,
}

/// Ein Teil des Formblatts: Form mit Strich, Farbe und Füllung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormElement {
    #[serde(flatten)]
    pub form: Form,
    /// Strichbreite
    #[serde(default = "duenn", skip_serializing_if = "ist_duenn")]
    pub breite: Laenge,
    #[serde(default = "tinte", skip_serializing_if = "ist_tinte")]
    pub farbe: Rgb,
    /// Füllung für Rechteck und Kreis
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuellung: Option<Rgb>,
    /// Nur bei Text
    #[serde(default, skip_serializing_if = "ist_mitte")]
    pub ausrichtung: Ausrichtung,
    /// Rechteck als Platz für ein Bild: Name in `Formblatt::bilder`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bild: Option<String>,
}

fn duenn() -> Laenge {
    DUENN
}
fn ist_duenn(b: &Laenge) -> bool {
    *b == DUENN
}
fn tinte() -> Rgb {
    TINTE
}
fn ist_tinte(f: &Rgb) -> bool {
    *f == TINTE
}
fn ist_mitte(a: &Ausrichtung) -> bool {
    *a == Ausrichtung::Mitte
}

impl FormElement {
    pub fn neu(form: Form) -> FormElement {
        FormElement {
            form,
            breite: DUENN,
            farbe: TINTE,
            fuellung: None,
            ausrichtung: Ausrichtung::Mitte,
            bild: None,
        }
    }

    /// Text; `position` = Bezugspunkt der Ausrichtung, senkrecht mittig.
    pub fn text(position: Punkt, text: &str, hoehe_mm: f64, ausrichtung: Ausrichtung) -> Self {
        FormElement {
            ausrichtung,
            ..FormElement::neu(Form::Text {
                position,
                text: text.into(),
                hoehe: Laenge::mm_f(hoehe_mm),
            })
        }
    }

    fn rechteck(r: Rechteck, breite: Laenge) -> Self {
        FormElement {
            breite,
            ..FormElement::neu(Form::Rechteck { a: r.min, b: r.max })
        }
    }
}

/// Ein Bild (Logo), als PNG in der Datei: der Plan braucht keine Zusatzdatei.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bild {
    /// Größe in Pixeln
    pub breite: u32,
    pub hoehe: u32,
    /// PNG-Datei als Base64-Text
    pub png: String,
}

/// Die ganze Zeichnung. Leer = Blatt ohne Rahmen.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Formblatt {
    pub elemente: Vec<FormElement>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bilder: BTreeMap<String, Bild>,
}

impl Formblatt {
    /// Bild aufnehmen. Gibt den Namen zurück ("logo", "logo 2", …).
    /// Dasselbe Bild wird nur einmal gespeichert.
    pub fn bild_aufnehmen(&mut self, name: &str, bild: Bild) -> String {
        if let Some((n, _)) = self.bilder.iter().find(|(_, b)| **b == bild) {
            return n.clone();
        }
        let name = if name.trim().is_empty() {
            "Bild"
        } else {
            name.trim()
        };
        let frei = std::iter::once(name.to_string())
            .chain((2..).map(|n| format!("{name} {n}")))
            .find(|n| !self.bilder.contains_key(n))
            .unwrap_or_default();
        self.bilder.insert(frei.clone(), bild);
        frei
    }

    /// Bilder wegwerfen, die kein Element mehr benutzt.
    pub fn aufraeumen(&mut self) {
        let elemente = &self.elemente;
        self.bilder
            .retain(|n, _| elemente.iter().any(|e| e.bild.as_ref() == Some(n)));
    }
}

/// Was beim automatischen Erzeugen dabei ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beschriftung {
    pub oben: bool,
    pub unten: bool,
    pub links: bool,
    pub rechts: bool,
    pub schriftfeld: bool,
}

impl Default for Beschriftung {
    fn default() -> Self {
        Beschriftung {
            oben: true,
            unten: false,
            links: true,
            rechts: false,
            schriftfeld: true,
        }
    }
}

impl Beschriftung {
    /// Platz der Randleisten (links, oben, rechts, unten).
    fn platz(self, leiste: Laenge) -> [Laenge; 4] {
        [self.links, self.oben, self.rechts, self.unten]
            .map(|an| if an { leiste } else { Laenge(0) })
    }
}

/// Rahmen frei auf dem Papier: `ecke` = Abstand links/oben, `groesse` = Breite/Höhe
/// außen (mm, mit Randleisten). Papier, Spalten und Zeilen kommen aus `format`.
pub fn format_mit_rahmen(
    format: &Blattformat,
    ecke: (f64, f64),
    groesse: (f64, f64),
    b: Beschriftung,
) -> Result<Blattformat, VorlageFehler> {
    let [links, oben, rechts, unten] = b.platz(format.randleiste).map(Laenge::als_mm);
    // Auf 0,1 mm abrunden: der Rahmen wird nie größer als gewünscht
    let teil = |mm: f64, n: u32| (mm / n.max(1) as f64 * 10.0 + 1e-6).floor() / 10.0;
    let spalte = teil(groesse.0 - links - rechts, format.spalten);
    let zeile = teil(groesse.1 - oben - unten, format.zeilen);
    if spalte < MIN_FELD_MM || zeile < MIN_FELD_MM {
        return Err(VorlageFehler::FeldZuKlein);
    }
    let f = Blattformat {
        links: Laenge::mm_f(ecke.0 + links),
        oben: Laenge::mm_f(ecke.1 + oben),
        spalten_breite: Laenge::mm_f(spalte),
        zeilen_hoehe: Laenge::mm_f(zeile),
        ..*format
    };
    let (z, papier) = (f.zeichenbereich(), f.papier());
    let ende = Punkt::neu(
        z.max.x + Laenge::mm_f(rechts),
        z.max.y + Laenge::mm_f(unten),
    );
    if !papier.enthaelt(Punkt::mm_f(ecke.0, ecke.1)) || !papier.enthaelt(ende) {
        return Err(VorlageFehler::RahmenPasstNicht);
    }
    let feld = Schriftfeld::bereich(&f);
    if b.schriftfeld && !z.enthaelt(feld.min) {
        return Err(VorlageFehler::SchriftfeldPasstNicht);
    }
    Ok(f)
}

/// Mitte eines Rechtecks.
fn mitte(r: &Rechteck) -> Punkt {
    Punkt::neu(
        Laenge((r.min.x.0 + r.max.x.0) / 2),
        Laenge((r.min.y.0 + r.max.y.0) / 2),
    )
}

/// Formblatt aus Spalten und Zeilen: Rahmen, Randleisten, Schriftfeld.
pub fn erzeugen(format: &Blattformat, b: Beschriftung) -> Formblatt {
    let z = format.zeichenbereich();
    let leiste = format.randleiste;
    let [links, oben, rechts, unten] = b.platz(leiste);
    let aussen = Rechteck {
        min: Punkt::neu(z.min.x - links, z.min.y - oben),
        max: Punkt::neu(z.max.x + rechts, z.max.y + unten),
    };
    let mut e = vec![
        FormElement::rechteck(aussen, DICK),
        FormElement::rechteck(z, DICK),
    ];
    let mut zelle = |r: Rechteck, text: String| {
        e.push(FormElement::rechteck(r, DUENN));
        e.push(FormElement::text(mitte(&r), &text, 3.5, Ausrichtung::Mitte));
    };
    for (i, sp) in (1..=format.spalten).filter_map(|i| Some((i, format.spalte(i)?))) {
        for (an, y0, y1) in [
            (b.oben, z.min.y - leiste, z.min.y),
            (b.unten, z.max.y, z.max.y + leiste),
        ] {
            if an {
                let r = Rechteck {
                    min: Punkt::neu(sp.min.x, y0),
                    max: Punkt::neu(sp.max.x, y1),
                };
                zelle(r, format.spalten_nummer(i).to_string());
            }
        }
    }
    for (i, ze) in (0..format.zeilen).filter_map(|i| Some((i, format.zeile(i)?))) {
        for (an, x0, x1) in [
            (b.links, z.min.x - leiste, z.min.x),
            (b.rechts, z.max.x, z.max.x + leiste),
        ] {
            if an {
                let r = Rechteck {
                    min: Punkt::neu(x0, ze.min.y),
                    max: Punkt::neu(x1, ze.max.y),
                };
                zelle(r, format.zeilen_name(i).to_string());
            }
        }
    }
    if b.schriftfeld {
        schriftfeld(&mut e, format);
    }
    Formblatt {
        elemente: e,
        bilder: BTreeMap::new(),
    }
}

/// Schriftfeld: Überschrift klein oben links, Inhalt (Variable) unten links.
fn schriftfeld(e: &mut Vec<FormElement>, format: &Blattformat) {
    e.push(FormElement {
        fuellung: Some(PAPIER),
        ..FormElement::rechteck(Schriftfeld::bereich(format), DUENN)
    });
    for zelle in Schriftfeld::zellen(format) {
        let r = zelle.bereich;
        e.push(FormElement::rechteck(r, DUENN));
        // Höhen: Schrift ist 1,25 × Texthöhe, Position ist die Mitte
        let kopf = Punkt::neu(r.min.x + Laenge::mm(1), r.min.y + Laenge::mm(2));
        e.push(FormElement::text(
            kopf,
            zelle.ueberschrift,
            1.6,
            Ausrichtung::Links,
        ));
        let inhalt = Punkt::neu(r.min.x + Laenge::mm(3), r.max.y - Laenge::mm_f(2.75));
        let variable = format!("{{{}}}", zelle.inhalt.variable());
        e.push(FormElement::text(
            inhalt,
            &variable,
            2.8,
            Ausrichtung::Links,
        ));
    }
}

mod anpassen;
pub use anpassen::anpassen;

impl SchriftfeldInhalt {
    /// Name der Variable für diesen Inhalt, z. B. "firma" → {firma}.
    pub fn variable(self) -> &'static str {
        match self {
            SchriftfeldInhalt::Firma => "firma",
            SchriftfeldInhalt::Titel => "titel",
            SchriftfeldInhalt::Sachnummer => "sachnummer",
            SchriftfeldInhalt::Dokumentenart => "dokumentenart",
            SchriftfeldInhalt::ErstelltDurch => "erstellt_durch",
            SchriftfeldInhalt::Ausgabedatum => "ausgabedatum",
            SchriftfeldInhalt::Abteilung => "abteilung",
            SchriftfeldInhalt::GenehmigtVon => "genehmigt_von",
            SchriftfeldInhalt::Massstab => "massstab",
            SchriftfeldInhalt::Blatt => "blatt",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texte(f: &Formblatt) -> Vec<&str> {
        f.elemente
            .iter()
            .filter_map(|e| match &e.form {
                Form::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn erzeugen_mit_start_und_allen_seiten() {
        let mut format = Blattformat::a4_quer();
        format.spalte_start = 9;
        format.zeile_start = 2;
        let alle = Beschriftung {
            unten: true,
            rechts: true,
            schriftfeld: false,
            ..Default::default()
        };
        let f = erzeugen(&format, alle);
        let t = texte(&f);
        // 8 Spalten ab 9, 6 Zeilen ab C, jeweils auf zwei Seiten
        assert_eq!(t.len(), 2 * 8 + 2 * 6);
        assert_eq!(t.iter().filter(|t| **t == "16").count(), 2);
        assert_eq!(t.iter().filter(|t| **t == "H").count(), 2);
        assert!(!t.contains(&"1") && !t.contains(&"A"));
        let feld = format.feld_bei(Punkt::mm(30, 30)).unwrap();
        assert_eq!(feld.to_string(), "C9");
        let papier = format.papier();
        for e in &f.elemente {
            if !matches!(e.form, Form::Text { .. }) {
                let (a, b) = e.form.grenzen();
                assert!(papier.enthaelt(a) && papier.enthaelt(b));
            }
        }
    }

    #[test]
    fn rahmen_frei_auf_dem_papier() {
        // 277 × 190 mm, 10 mm Abstand, wie im Dialog
        let a4 = Blattformat::a4_quer();
        let b = Beschriftung {
            rechts: true,
            ..Default::default()
        };
        let f = format_mit_rahmen(&a4, (10.0, 10.0), (277.0, 190.0), b).unwrap();
        let (min, max) = erzeugen(&f, b).elemente[0].form.grenzen();
        assert_eq!(min, Punkt::mm(10, 10));
        assert!(
            max.x <= Laenge::mm(287) && max.x > Laenge::mm(286),
            "{max:?}"
        );
        let fehler = |ecke, groesse| format_mit_rahmen(&a4, ecke, groesse, b).unwrap_err();
        assert_eq!(
            fehler((30.0, 10.0), (277.0, 190.0)),
            VorlageFehler::RahmenPasstNicht
        );
        assert_eq!(
            fehler((10.0, 10.0), (60.0, 190.0)),
            VorlageFehler::FeldZuKlein
        );
        assert_eq!(
            fehler((10.0, 10.0), (120.0, 190.0)),
            VorlageFehler::SchriftfeldPasstNicht
        );
        // Alte Dateien ohne Start laden weiter
        let text = serde_json::to_string(&a4).unwrap();
        assert!(!text.contains("start"));
        assert_eq!(serde_json::from_str::<Blattformat>(&text).unwrap(), a4);
    }

    #[test]
    fn speichern_und_laden() {
        let mut f = erzeugen(&Blattformat::a4_quer(), Beschriftung::default());
        assert!(texte(&f).contains(&"{firma}"));
        let bild = Bild {
            breite: 2,
            hoehe: 1,
            png: "AAAA".into(),
        };
        let name = f.bild_aufnehmen("logo", bild.clone());
        assert_eq!(f.bild_aufnehmen("anders", bild.clone()), "logo");
        let zweites = Bild { breite: 3, ..bild };
        assert_eq!(f.bild_aufnehmen("logo", zweites), "logo 2");
        f.elemente.push(FormElement {
            bild: Some(name),
            ..FormElement::neu(Form::rechteck_mm((0.0, 0.0), (20.0, 10.0)))
        });
        let text = serde_json::to_string(&f).unwrap();
        assert_eq!(serde_json::from_str::<Formblatt>(&text).unwrap(), f);
        // Unbenutztes Bild verschwindet
        f.aufraeumen();
        assert_eq!(f.bilder.keys().collect::<Vec<_>>(), ["logo"]);
    }
}
